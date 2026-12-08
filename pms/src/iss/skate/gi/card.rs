//! The skate park's light baked on the graphics card: gi.rs's bake, ray for ray where it
//! can be (its tree, its dice, its ways out of a surface, card.hlsl), with more of it than the processor can afford: every texel
//! gathers (none filled in between), three bounces, about four times the rays, the lamps' shadows soft (six rays to each lamp's
//! head, a ball a fifth of a metre round), the probes with twice the rays; smoothed once rather than twice, as there's less noise
//! to take out.
//!
//! - **On the device the TVs draw with** (straight.rs's `held`), never one of its own, and only a real graphics card's (gpu.rs's
//!   `usable`: Windows' software one is refused, and the processor bakes). Compiled by Windows' own compiler, kept compiled with
//!   the TVs' shaders (gpu.rs's `kept_shaders`).
//! - **In slices**, a sixteen-thousand-odd texels a dispatch, the device's lock held only to hand each over, then waited for
//!   without it (gpu.rs's `Wait`), and a rest as long as it took: a frame of the TVs' never waits behind more than a slice.
//! - **What it makes** comes back to the processor, the texels and the probes, and goes on as the processor's bake does (`Lightmaps`:
//!   the atlas, the file it's kept in). A few MB each way, a few ms.
//! - **Anything failing** (no device, a lost one, a shader that won't compile, a slice that doesn't come back in ten seconds) has
//!   the processor bake instead, as it did before; said in the log, once a run.

use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_FLAG, D3D11_BIND_SHADER_RESOURCE, D3D11_BIND_UNORDERED_ACCESS, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_RESOURCE_MISC_BUFFER_STRUCTURED, D3D11_SUBRESOURCE_DATA, D3D11_USAGE, D3D11_USAGE_DEFAULT, D3D11_USAGE_IMMUTABLE, D3D11_USAGE_STAGING, ID3D11Buffer, ID3D11ComputeShader, ID3D11DeviceContext, ID3D11ShaderResourceView, ID3D11UnorderedAccessView,
};

use super::{EARTH, Key, Light, Lightmaps, PREP, PROBE_FROM, PROBE_HIGH, PROBE_STEP, PROBES, SKY, SUN, Stuff};
use crate::gpu::{self, Wait};
use crate::straight::{self, Gpu};

/// How much the card does: each bounce's rays (strata round and out), the shadow rays to a lamp's head, the probes' rays (four
/// round, and out), how many times what's baked is smoothed.
#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    pub bounces: &'static [(u32, u32)],
    pub soft: u32,
    pub probe: (u32, u32),
    pub smooth: u32,
}

/// The card's: more light.
pub(super) const MORE: Plan = Plan { bounces: &[(6, 8), (4, 6), (3, 4)], soft: 6, probe: (4, 12), smooth: 1 };

/// Texels (or probes' ways) a dispatch.
const SLICE: u32 = 16_384;

/// The shaders' entry points, as card.hlsl has them.
const STAGES: [(&str, &str); 4] = [("direct_cs", "cs_5_0"), ("gather_cs", "cs_5_0"), ("smooth_cs", "cs_5_0"), ("probe_cs", "cs_5_0")];

/// The constants a dispatch has, as card.hlsl's `Bake`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Consts {
    sun: [f32; 4],
    earth: [f32; 4],
    sky: f32,
    no_map: f32,
    lamps_on: u32,
    count: u32,
    from: u32,
    rays_a: u32,
    rays_b: u32,
    bounce: u32,
    tile_count: u32,
    lamp_count: u32,
    soft: u32,
    probe_w: u32,
    probe_at: [f32; 4],
}

/// A buffer of `T`s on the card and its views: read by the shaders, and written by them if it's one they make.
struct Buf {
    buf: ID3D11Buffer,
    srv: ID3D11ShaderResourceView,
    uav: Option<ID3D11UnorderedAccessView>,
}

fn structured<T: Copy>(gpu: &Gpu, items: &[T], count: usize, writes: bool) -> Result<Buf, String> {
    let stride = size_of::<T>() as u32;
    let count = count.max(1);
    let bind = if writes { D3D11_BIND_FLAG(D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_UNORDERED_ACCESS.0) } else { D3D11_BIND_SHADER_RESOURCE };
    let usage: D3D11_USAGE = if writes { D3D11_USAGE_DEFAULT } else { D3D11_USAGE_IMMUTABLE };
    let desc = D3D11_BUFFER_DESC { ByteWidth: stride * count as u32, Usage: usage, BindFlags: bind.0 as u32, CPUAccessFlags: 0, MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32, StructureByteStride: stride };
    // An immutable buffer must be made with what's in it: one of nothing is one zeroed thing.
    let zero = vec![0u8; stride as usize];
    let bytes: &[u8] = if items.is_empty() { &zero } else { gpu::as_bytes(items) };
    let init = D3D11_SUBRESOURCE_DATA { pSysMem: bytes.as_ptr().cast(), SysMemPitch: 0, SysMemSlicePitch: 0 };
    let d = gpu.device();
    let mut buf = None;
    unsafe { d.CreateBuffer(&desc, if writes { None } else { Some(&raw const init) }, Some(&mut buf)) }.map_err(|e| format!("a buffer: {e}"))?;
    let buf = buf.ok_or("a buffer")?;
    let mut srv = None;
    unsafe { d.CreateShaderResourceView(&buf, None, Some(&mut srv)) }.map_err(|e| format!("a view: {e}"))?;
    let mut uav = None;
    if writes {
        unsafe { d.CreateUnorderedAccessView(&buf, None, Some(&mut uav)) }.map_err(|e| format!("a view to write: {e}"))?;
    }
    Ok(Buf { buf, srv: srv.ok_or("a view")?, uav })
}

/// The park as the shaders read it: its triangles, tree, faces' stuff and maps, tiles, texels, lamps and each tile's lamps.
struct Park {
    views: [ID3D11ShaderResourceView; 8],
    texels: u32,
    tiles: u32,
    lamps: u32,
}

fn park(gpu: &Gpu) -> Result<Park, String> {
    let p = &*PREP;
    let tris: Vec<[[f32; 4]; 5]> = p.tris.iter().map(|t| [[t.v0[0], t.v0[1], t.v0[2], f32::from_bits(t.face)], [t.e1[0], t.e1[1], t.e1[2], 0.0], [t.e2[0], t.e2[1], t.e2[2], 0.0], [t.uv[0][0], t.uv[0][1], t.uv[1][0], t.uv[1][1]], [t.uv[2][0], t.uv[2][1], 0.0, 0.0]]).collect();
    let stuff: Vec<[f32; 4]> = p.stuff.iter().map(|s| match s {
        Stuff::Gives(c) => [c[0], c[1], c[2], 0.0],
        Stuff::Glows(c) => [c[0], c[1], c[2], 1.0],
        Stuff::Gone => [0.0, 0.0, 0.0, 2.0],
    }).collect();
    let maps: Vec<[u32; 4]> = p.maps.iter().map(|m| m.map_or([0; 4], |m| [u32::from(m.tx), u32::from(m.ty), m.first, 1])).collect();
    let tiles: Vec<[u32; 4]> = p.tiles.iter().map(|t| [u32::from(t.w), u32::from(t.h), t.at, 0]).collect();
    let texels: Vec<[f32; 4]> = p.texels.iter().flat_map(|t| [[t.p[0], t.p[1], t.p[2], f32::from_bits(t.tile)], [t.n[0], t.n[1], t.n[2], 0.0]]).collect();
    let lamps: Vec<[f32; 4]> = p.lamps.iter().flat_map(|l| [[l.p[0], l.p[1], l.p[2], l.edge], [l.dir[0], l.dir[1], l.dir[2], l.full], [l.light[0], l.light[1], l.light[2], 0.0]]).collect();
    // Where each tile's list begins (one more than the tiles), then the lists, each a lamp's number.
    let mut lamps_for: Vec<u32> = Vec::with_capacity(p.tiles.len() + 1);
    let mut lists: Vec<u32> = Vec::new();
    for list in &p.lamps_for {
        lamps_for.push(lists.len() as u32);
        lists.extend(list.iter().map(|k| u32::from(*k)));
    }
    lamps_for.push(lists.len() as u32);
    lamps_for.extend(lists);
    let views = [
        structured(gpu, &tris, tris.len(), false)?.srv,
        structured(gpu, &p.nodes, p.nodes.len(), false)?.srv,
        structured(gpu, &stuff, stuff.len(), false)?.srv,
        structured(gpu, &maps, maps.len(), false)?.srv,
        structured(gpu, &tiles, tiles.len(), false)?.srv,
        structured(gpu, &texels, texels.len(), false)?.srv,
        structured(gpu, &lamps, lamps.len(), false)?.srv,
        structured(gpu, &lamps_for, lamps_for.len(), false)?.srv,
    ];
    Ok(Park { views, texels: p.texels.len() as u32, tiles: p.tiles.len() as u32, lamps: p.lamps.len() as u32 })
}

/// A bake under way on `gpu`: its shaders, the park, the constants' buffer, and the fence.
struct Bake<'a> {
    gpu: &'a Gpu,
    shaders: Vec<ID3D11ComputeShader>,
    park: Park,
    consts: ID3D11Buffer,
    wait: Wait,
    /// How long the card's been working, all told, and how long the bake's rested.
    worked: Duration,
    rest: f32,
}

impl Bake<'_> {
    /// `stage` over `count` things, a slice at a time, reading `reads` (after the park's, from t8) and writing `out`.
    fn pass(&mut self, stage: usize, count: u32, reads: [Option<&Buf>; 2], out: &Buf, consts: &mut Consts) -> Result<(), String> {
        consts.count = count;
        let mut from = 0;
        while from < count {
            consts.from = from;
            let n = (count - from).min(SLICE);
            let value = {
                let c = self.gpu.context()?;
                unsafe {
                    c.UpdateSubresource(&self.consts, 0, None, (&raw const *consts).cast(), 0, 0);
                    c.CSSetShader(&self.shaders[stage], None);
                    let views: Vec<Option<ID3D11ShaderResourceView>> = self.park.views.iter().cloned().map(Some).chain(reads.iter().map(|r| r.map(|b| b.srv.clone()))).collect();
                    c.CSSetShaderResources(0, Some(&views));
                    c.CSSetUnorderedAccessViews(0, 1, Some(&out.uav.clone()), None);
                    c.CSSetConstantBuffers(0, Some(&[Some(self.consts.clone())]));
                    c.Dispatch(n.div_ceil(64), 1, 1);
                    unbind(&c, views.len() as u32);
                }
                self.wait.signal(&c).map_err(|e| format!("a fence: {e}"))?
            };
            let began = Instant::now();
            if !self.wait.done(self.gpu, value, Duration::from_secs(10))? {
                return Err("a slice didn't come back in ten seconds".into());
            }
            let took = began.elapsed();
            self.worked += took;
            if self.rest > 0.0 {
                std::thread::sleep(took.mul_f32(self.rest).max(Duration::from_millis(1)));
            }
            from += n;
        }
        Ok(())
    }

    /// `buf`'s `count` float4s, copied back.
    fn back(&mut self, buf: &Buf, count: usize) -> Result<Vec<[f32; 4]>, String> {
        let bytes = (count.max(1) * 16) as u32;
        let desc = D3D11_BUFFER_DESC { ByteWidth: bytes, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32, StructureByteStride: 16 };
        let mut staging = None;
        unsafe { self.gpu.device().CreateBuffer(&desc, None, Some(&mut staging)) }.map_err(|e| format!("a buffer to read: {e}"))?;
        let staging = staging.ok_or("a buffer to read")?;
        let value = {
            let c = self.gpu.context()?;
            unsafe { c.CopyResource(&staging, &buf.buf) };
            self.wait.signal(&c).map_err(|e| format!("a fence: {e}"))?
        };
        if !self.wait.done(self.gpu, value, Duration::from_secs(10))? {
            return Err("what was baked didn't come back in ten seconds".into());
        }
        let c = self.gpu.context()?;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe { c.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }.map_err(|e| format!("reading it: {e}"))?;
        // SAFETY: mapped for reading, `count` float4s long, till it's unmapped below.
        let out = unsafe { std::slice::from_raw_parts(mapped.pData.cast::<[f32; 4]>(), count) }.to_vec();
        unsafe { c.Unmap(&staging, 0) };
        Ok(out)
    }
}

/// Nothing left bound to the compute stage: the TVs' drawing finds it as it left it.
unsafe fn unbind(c: &ID3D11DeviceContext, views: u32) {
    let none: Vec<Option<ID3D11ShaderResourceView>> = vec![None; views as usize];
    let no_uav: Option<ID3D11UnorderedAccessView> = None;
    unsafe {
        c.CSSetShaderResources(0, Some(&none));
        c.CSSetUnorderedAccessViews(0, 1, Some(&no_uav), None);
        c.CSSetShader(None::<&ID3D11ComputeShader>, None);
    }
}

/// The light for `light` (`key`) baked on the card the TVs draw with, as `plan` says, resting `rest` (as a part of each slice's
/// time) between slices: none if there's no card to bake on, or anything fails (said, once a run).
pub(super) fn bake(key: Key, light: &Light, number: u32, plan: Plan, rest: f32) -> Option<Lightmaps> {
    if gpu::forced_cpu() {
        return None;
    }
    let held = straight::held()?;
    if gpu::usable(&held).is_err() {
        return None;
    }
    match bake_on(&held, key, light, number, plan, rest) {
        Ok((lm, worked)) => {
            said(&format!("Number One: the skate park's light baked on the graphics card ({} ms of its time)", worked.as_millis()));
            Some(lm)
        }
        Err(e) => {
            said(&format!("Number One: the skate park's light couldn't be baked on the graphics card, so the processor bakes it: {e}"));
            None
        }
    }
}

/// `what` in the log, once a run for each kind.
fn said(what: &str) {
    static SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let kind: String = what.chars().take(60).collect();
    if let Ok(mut said) = SAID.lock()
        && !said.contains(&kind)
    {
        said.push(kind);
        crate::log(what);
    }
}

/// The bake on `gpu`; and how long the card worked at it.
pub(super) fn bake_on(gpu: &Gpu, key: Key, light: &Light, number: u32, plan: Plan, rest: f32) -> Result<(Lightmaps, Duration), String> {
    #[cfg(not(test))]
    let kept = Some(pms_tap::data_dir().join("shaders"));
    #[cfg(test)]
    let kept: Option<std::path::PathBuf> = None;
    let blobs = gpu::kept_shaders(include_str!("card.hlsl"), "skate-light", kept.as_deref(), &STAGES, false)?;
    let d = gpu.device();
    let shaders = blobs
        .iter()
        .map(|b| {
            let mut s = None;
            unsafe { d.CreateComputeShader(b, None, Some(&mut s)) }.map_err(|e| format!("a shader: {e}"))?;
            s.ok_or_else(|| "a shader".to_string())
        })
        .collect::<Result<Vec<_>, String>>()?;
    let park = park(gpu)?;
    let consts = gpu::buffer(d, size_of::<Consts>() as u32, D3D11_USAGE_DEFAULT, windows::Win32::Graphics::Direct3D11::D3D11_BIND_CONSTANT_BUFFER, 0, None).map_err(|e| format!("its constants: {e}"))?;
    let wait = Wait::new(gpu).map_err(|e| format!("a fence: {e}"))?;
    let texels = park.texels;
    let probes = (PROBES.0 * PROBES.1 * 6) as u32;
    let mut b = Bake { gpu, shaders, park, consts, wait, worked: Duration::ZERO, rest };
    let first = structured::<[f32; 4]>(gpu, &[], texels as usize, true)?;
    let ping = structured::<[f32; 4]>(gpu, &[], texels as usize, true)?;
    let pong = structured::<[f32; 4]>(gpu, &[], texels as usize, true)?;
    let probes_out = structured::<[f32; 4]>(gpu, &[], probes as usize, true)?;
    let sky = SKY.0 * light.sun.1 + SKY.1 * (1.0 - light.sun.1);
    let mut c = Consts {
        sun: [light.sun.0[0], light.sun.0[1], light.sun.0[2], SUN * light.sun.1],
        earth: [light.earth.0[0], light.earth.0[1], light.earth.0[2], EARTH * light.earth.1],
        sky,
        no_map: sky + SUN * light.sun.1 * 0.5 + EARTH * light.earth.1 * 0.5,
        lamps_on: u32::from(key.lamps),
        tile_count: b.park.tiles,
        lamp_count: b.park.lamps,
        soft: plan.soft,
        probe_w: PROBES.0 as u32,
        probe_at: [PROBE_FROM[0], PROBE_HIGH, PROBE_FROM[1], PROBE_STEP],
        ..Consts::default()
    };
    // Straight; then each bounce, the light before it read and straight added; then smoothed; then the probes, from what's baked.
    b.pass(0, texels, [None, None], &first, &mut c)?;
    let mut lit = &first;
    for (bounce, &(ra, rb)) in plan.bounces.iter().enumerate() {
        (c.rays_a, c.rays_b, c.bounce) = (ra, rb, bounce as u32);
        let out = if bounce % 2 == 0 { &ping } else { &pong };
        b.pass(1, texels, [Some(lit), Some(&first)], out, &mut c)?;
        lit = out;
    }
    for _ in 0..plan.smooth {
        let out = if std::ptr::eq(lit, &ping) { &pong } else { &ping };
        b.pass(2, texels, [Some(lit), None], out, &mut c)?;
        lit = out;
    }
    (c.rays_a, c.rays_b) = plan.probe;
    b.pass(3, probes, [Some(lit), None], &probes_out, &mut c)?;
    let light_back = b.back(lit, texels as usize)?;
    let probes_back = b.back(&probes_out, probes as usize)?;
    let lit: Vec<[f32; 3]> = light_back.iter().map(|l| [l[0], l[1], l[2]]).collect();
    let probes: Vec<[[f32; 3]; 6]> = probes_back.as_chunks::<6>().0.iter().map(|w| std::array::from_fn(|k| [w[k][0], w[k][1], w[k][2]])).collect();
    Ok((Lightmaps::of(number, key, lit, probes), b.worked))
}
