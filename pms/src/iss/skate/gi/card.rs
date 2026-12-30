//! The skate park's light baked on the graphics card: gi.rs's bake, number for number (its tree, its dice, its rounds, card.hlsl),
//! with more rounds than the processor can afford.
//!
//! - **On the card the TVs draw with**, only while they have a device there (pms-draw's straight.rs, `held`) and only a real graphics
//!   card's (its gpu.rs's `usable`: Windows' software one is refused, and the processor bakes); but on a device of its own beside
//!   theirs (`beside`), trimmed and let go when the bake's done, which gives back all the bake took. Baked on theirs, the driver kept
//!   ~113 MB of the card's (and ~150 MB of the process's) for as long as there was a set. Compiled by Windows' own compiler, kept
//!   compiled with the TVs' shaders (gpu.rs's `kept_shaders`), and compiled again, once, if what's kept won't do.
//! - **In slices**, as many texels a dispatch as take the card about `A_SLICE`, the device's lock held only to hand each over, then
//!   waited for without it (gpu.rs's `Wait`), and a rest of `REST` times as long as it took: the card's never more than a slice
//!   from the TVs' next frame. How long a slice took is the card's own clock's (`Clock`): what was ahead of it, the TVs' frames, isn't the
//!   bake's, and counted as its own it shrank the slices to nothing and stopped the bake before it was half done.
//! - **What it makes** comes back to the processor, the texels and the probes, when some of it's due to be shown and once it's done,
//!   and goes on as the processor's bake does (`Lightmaps`: the atlas, the file it's kept in). What's shown meanwhile comes back
//!   as it's drawn, packed by the card (`pack_cs`, over the light there was before where there was), 4 bytes a texel.
//! - **Anything failing** (no device, a lost one, a shader that won't compile, a slice that doesn't come back in ten seconds) has
//!   the processor bake instead, as it did before; said in the log, once a run.

use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::{
    D3D11_ASYNC_GETDATA_DONOTFLUSH, D3D11_QUERY, D3D11_QUERY_DATA_TIMESTAMP_DISJOINT, D3D11_QUERY_DESC, D3D11_QUERY_TIMESTAMP, D3D11_QUERY_TIMESTAMP_DISJOINT, ID3D11Query, D3D11_BIND_FLAG, D3D11_BIND_SHADER_RESOURCE, D3D11_BIND_UNORDERED_ACCESS, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_RESOURCE_MISC_BUFFER_STRUCTURED, D3D11_SUBRESOURCE_DATA, D3D11_USAGE, D3D11_USAGE_DEFAULT, D3D11_USAGE_IMMUTABLE, D3D11_USAGE_STAGING, ID3D11Buffer, ID3D11ComputeShader, ID3D11DeviceContext, ID3D11ShaderResourceView, ID3D11UnorderedAccessView,
};

use super::{At, ENOUGH, GEN, Key, LAID, Light, Lightmaps, Over, Plan, Prep, Showing, Stuff, at_round, counts};
use pms_draw::gpu::{self, Wait};
use pms_draw::straight::{self, Gpu};

/// Texels (or probes' ways) a dispatch, at first, and at the least and the most; how long one's meant to take the card.
const SLICE: (u32, u32, u32) = (16_384, 2_048, 131_072);
const A_SLICE: Duration = Duration::from_millis(4);
/// How long the bake rests after each slice, as a part of how long the card took over it: the TVs' frames have the card the rest.
pub(super) const REST: f32 = 1.0;
/// How many ways a probe's side looks while the bake's still at it.
const PROBE_MEANWHILE: u32 = 24;

/// The shaders' entry points, as card.hlsl has them.
const STAGES: [(&str, &str); 5] = [("round_cs", "cs_5_0"), ("sum_cs", "cs_5_0"), ("smooth_cs", "cs_5_0"), ("probe_cs", "cs_5_0"), ("pack_cs", "cs_5_0")];
const ROUND: usize = 0;
const SUM: usize = 1;
const SMOOTH: usize = 2;
const PROBE: usize = 3;
const PACK: usize = 4;

/// The constants a dispatch has, as card.hlsl's `Bake`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Consts {
    sun: [f32; 4],
    earth: [f32; 4],
    sky: f32,
    no_map: f32,
    lamps: f32,
    count: u32,
    from: u32,
    till: u32,
    round: u32,
    rays: u32,
    tile_count: u32,
    lamp_count: u32,
    much: f32,
    more: f32,
    /// For `pack_cs`: whether there's light from before to show it over (`Old`), by `much` of the new.
    over: u32,
    pad: [u32; 3],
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

/// The park as the shaders read it (card.hlsl's t0 to t12).
struct Park {
    views: Vec<ID3D11ShaderResourceView>,
    tiles: u32,
    lamps: u32,
}

/// Where each tile's list begins (one more than the tiles), then the lists.
fn lists<T, U: Copy>(of: &[Vec<T>], from: impl Fn(u32) -> U, to: impl Fn(&T) -> U) -> Vec<U> {
    let mut out: Vec<U> = Vec::with_capacity(of.len() + 1);
    let mut at = 0;
    for list in of {
        out.push(from(at));
        at += list.len() as u32;
    }
    out.push(from(at));
    out.extend(of.iter().flatten().map(to));
    out
}

fn park(gpu: &Gpu, p: &Prep) -> Result<Park, String> {
    let four = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
    let tris: Vec<[[f32; 4]; 5]> = p.tris.iter().map(|t| [four(t.v0, f32::from_bits(t.face)), four(t.e1, if t.thin { 1.0 } else { 0.0 }), four(t.e2, 0.0), [t.uv[0][0], t.uv[0][1], t.uv[1][0], t.uv[1][1]], [t.uv[2][0], t.uv[2][1], 0.0, 0.0]]).collect();
    let stuff: Vec<[f32; 4]> = p.stuff.iter().map(|s| match s {
        Stuff::Gives(c) => four(*c, 0.0),
        Stuff::Glows(c, looked_at) => four(*c, if *looked_at { 3.0 } else { 1.0 }),
        Stuff::Gone => [0.0, 0.0, 0.0, 2.0],
    }).collect();
    let maps: Vec<[u32; 4]> = LAID.maps.iter().map(|m| m.map_or([0; 4], |m| [u32::from(m.tx), u32::from(m.ty), m.first, 1])).collect();
    let tiles: Vec<[u32; 4]> = LAID.tiles.iter().map(|t| [u32::from(t.w), u32::from(t.h), t.at, 0]).collect();
    let patches: Vec<[[f32; 4]; 5]> = p.patches.iter().map(|t| std::array::from_fn(|k| if k < 4 { four(t.pts[k], t.of[k]) } else { four(t.n, 0.0) })).collect();
    let texels: Vec<[f32; 4]> = p.texels.iter().map(|t| four(t.n, f32::from_bits(t.tile))).collect();
    let lamps: Vec<[f32; 4]> = p.lamps.iter().flat_map(|l| [four(l.p, l.edge), four(l.dir, l.full), four(l.light, 0.0)]).collect();
    let bits: Vec<[[f32; 4]; 4]> = p.bits.iter().map(|b| [four(b.v0, b.up_to), four(b.e1, 0.0), four(b.e2, 0.0), four(b.n, 0.0)]).collect();
    let glows: Vec<[[u32; 4]; 2]> = p.glows.iter().map(|g| [four(g.rgb, g.area).map(f32::to_bits), [g.first, g.count, 0, 0]]).collect();
    let lamps_for = lists(&p.lamps_for, |at| at, |k| u32::from(*k));
    let glows_for = lists(&p.glows_for, |at| [at, 0], |(k, up_to)| [*k, up_to.to_bits()]);
    let views = vec![
        structured(gpu, &tris, tris.len(), false)?.srv,
        structured(gpu, &p.nodes, p.nodes.len(), false)?.srv,
        structured(gpu, &stuff, stuff.len(), false)?.srv,
        structured(gpu, &maps, maps.len(), false)?.srv,
        structured(gpu, &tiles, tiles.len(), false)?.srv,
        structured(gpu, &patches, patches.len(), false)?.srv,
        structured(gpu, &texels, texels.len(), false)?.srv,
        structured(gpu, &lamps, lamps.len(), false)?.srv,
        structured(gpu, &lamps_for, lamps_for.len(), false)?.srv,
        structured(gpu, &bits, bits.len(), false)?.srv,
        structured(gpu, &glows, glows.len(), false)?.srv,
        structured(gpu, &glows_for, glows_for.len(), false)?.srv,
        structured(gpu, &p.order, p.order.len(), false)?.srv,
    ];
    Ok(Park { views, tiles: p.patches.len() as u32, lamps: p.lamps.len() as u32 })
}

/// A buffer the processor reads, `count` `T`s long.
fn staging<T>(gpu: &Gpu, count: usize) -> Result<ID3D11Buffer, String> {
    let stride = size_of::<T>();
    let desc = D3D11_BUFFER_DESC { ByteWidth: (count.max(1) * stride) as u32, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32, StructureByteStride: stride as u32 };
    let mut staging = None;
    unsafe { gpu.device().CreateBuffer(&desc, None, Some(&mut staging)) }.map_err(|e| format!("a buffer to read: {e}"))?;
    staging.ok_or_else(|| "a buffer to read".into())
}

/// The card's own clock round a slice (timestamp queries): how long the card was at it, from when it got to it, so that the TVs'
/// frames queued ahead of it aren't counted as the bake's.
struct Clock {
    disjoint: ID3D11Query,
    from: ID3D11Query,
    to: ID3D11Query,
}

impl Clock {
    fn new(gpu: &Gpu) -> Option<Clock> {
        let query = |q: D3D11_QUERY| {
            let mut made = None;
            unsafe { gpu.device().CreateQuery(&D3D11_QUERY_DESC { Query: q, MiscFlags: 0 }, Some(&mut made)) }.ok()?;
            made
        };
        Some(Clock { disjoint: query(D3D11_QUERY_TIMESTAMP_DISJOINT)?, from: query(D3D11_QUERY_TIMESTAMP)?, to: query(D3D11_QUERY_TIMESTAMP)? })
    }

    /// Round what `hand` hands over on `c`, with the device's lock held.
    fn round(&self, c: &ID3D11DeviceContext, hand: impl FnOnce()) {
        unsafe {
            c.Begin(&self.disjoint);
            c.End(&self.from);
        }
        hand();
        unsafe {
            c.End(&self.to);
            c.End(&self.disjoint);
        }
    }

    /// How long the card was at it, once it's done: none if it can't say (its clock changed speed meanwhile), or not yet, after
    /// a few looks (Direct3D may know it's done a moment after the fence does).
    fn took(&self, gpu: &Gpu) -> Option<Duration> {
        for look in 0..4 {
            if look > 0 {
                std::thread::sleep(Duration::from_millis(1));
            }
            let mut d = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
            let (mut a, mut b) = (0u64, 0u64);
            let flag = D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32;
            let c = gpu.context().ok()?;
            // Each asked without waiting: a frequency of 0 or a stamp of 0 is one that isn't back yet.
            let got = unsafe {
                c.GetData(&self.disjoint, Some((&raw mut d).cast()), size_of_val(&d) as u32, flag).is_ok()
                    && c.GetData(&self.from, Some((&raw mut a).cast()), 8, flag).is_ok()
                    && c.GetData(&self.to, Some((&raw mut b).cast()), 8, flag).is_ok()
            };
            if got && d.Frequency > 0 && a != 0 && b != 0 {
                return (!d.Disjoint.as_bool() && b >= a).then(|| Duration::from_secs_f64(b.saturating_sub(a) as f64 / d.Frequency as f64));
            }
        }
        None
    }
}

/// A bake under way on `gpu`: its shaders, the park, the constants' buffer, and the fence.
struct Bake<'a> {
    gpu: &'a Gpu,
    shaders: Vec<ID3D11ComputeShader>,
    park: Park,
    consts: ID3D11Buffer,
    wait: Wait,
    /// How many things a dispatch is, for now; and at the most, whatever it takes.
    slice: u32,
    most: u32,
    /// How long the card's been working, all told, and how long the bake rests after each slice (times what it took).
    worked: Duration,
    rest: f32,
    /// The card's own clock, where it has one: without, how long a slice took is how long it was waited for.
    clock: Option<Clock>,
}

impl Bake<'_> {
    /// `stage` handed over, reading `reads` (after the park's, from t13) and writing `outs`.
    fn hand(&self, c: &ID3D11DeviceContext, stage: usize, reads: [Option<&Buf>; 3], outs: [Option<&Buf>; 3], consts: &Consts) {
        unsafe {
            c.UpdateSubresource(&self.consts, 0, None, (&raw const *consts).cast(), 0, 0);
            c.CSSetShader(&self.shaders[stage], None);
            let views: Vec<Option<ID3D11ShaderResourceView>> = self.park.views.iter().cloned().map(Some).chain(reads.iter().map(|r| r.map(|b| b.srv.clone()))).collect();
            let writes: [Option<ID3D11UnorderedAccessView>; 3] = outs.map(|o| o.and_then(|b| b.uav.clone()));
            c.CSSetShaderResources(0, Some(&views));
            c.CSSetUnorderedAccessViews(0, 3, Some(writes.as_ptr()), None);
            c.CSSetConstantBuffers(0, Some(&[Some(self.consts.clone())]));
            c.Dispatch((consts.till - consts.from).div_ceil(64), 1, 1);
            unbind(c, views.len() as u32);
        }
    }

    /// The next slice of `count` things from `consts.till` on, by what `hand` hands over; waited for, and rested after: none left
    /// when it's false.
    fn slice(&mut self, count: u32, consts: &mut Consts, hand: &dyn Fn(&Self, &ID3D11DeviceContext, &Consts)) -> Result<bool, String> {
        if consts.till >= count {
            return Ok(false);
        }
        (consts.count, consts.from) = (count, consts.till);
        consts.till = (consts.from + self.slice.min(self.most)).min(count);
        let value = {
            let c = self.gpu.context()?;
            match &self.clock {
                Some(clock) => clock.round(&c, || hand(self, &c, consts)),
                None => hand(self, &c, consts),
            }
            self.wait.signal(&c).map_err(|e| format!("a fence: {e}"))?
        };
        let began = Instant::now();
        if !self.wait.done(self.gpu, value, Duration::from_secs(10))? {
            return Err("a slice didn't come back in ten seconds".into());
        }
        let waited = began.elapsed();
        // The card's own time for it, where it can say: what was queued ahead of it isn't the bake's.
        let took = self.clock.as_ref().and_then(|c| c.took(self.gpu)).unwrap_or(waited);
        self.worked += took;
        if took > A_SLICE * 3 / 2 {
            self.slice = (self.slice / 2).max(SLICE.1);
        } else if took < A_SLICE / 2 && consts.till - consts.from == self.slice {
            self.slice = (self.slice * 2).min(SLICE.2);
        }
        if self.rest > 0.0 {
            std::thread::sleep(took.mul_f32(self.rest).max(Duration::from_micros(250)));
        }
        Ok(true)
    }

    /// `stage` over all `count` things, reading `reads` and writing `out`.
    fn pass(&mut self, stage: usize, count: u32, reads: [Option<&Buf>; 3], out: &Buf, consts: &mut Consts) -> Result<(), String> {
        (consts.from, consts.till) = (0, 0);
        while self.slice(count, consts, &|b, c, k| b.hand(c, stage, reads, [Some(out), None, None], k))? {}
        Ok(())
    }

    /// `stage` over all `count` things at once, for one that's quick over all of them (`pack_cs`): a slice of its own, not resting
    /// after it.
    fn whole(&mut self, stage: usize, count: u32, reads: [Option<&Buf>; 3], outs: [Option<&Buf>; 3], consts: &mut Consts) -> Result<(), String> {
        (consts.count, consts.from, consts.till) = (count, 0, count);
        let value = {
            let c = self.gpu.context()?;
            self.hand(&c, stage, reads, outs, consts);
            self.wait.signal(&c).map_err(|e| format!("a fence: {e}"))?
        };
        if !self.wait.done(self.gpu, value, Duration::from_secs(10))? {
            return Err("a pass didn't come back in ten seconds".into());
        }
        Ok(())
    }

    /// `buf`'s `count` float4s, copied back through `by` (`staging`).
    fn back(&mut self, buf: &Buf, by: &ID3D11Buffer, count: usize) -> Result<Vec<[f32; 3]>, String> {
        Ok(self.back_as::<[f32; 4]>(buf, by, count)?.into_iter().map(|l| [l[0], l[1], l[2]]).collect())
    }

    /// `buf`'s `count` `T`s, copied back through `by` (`staging`).
    fn back_as<T: Copy>(&mut self, buf: &Buf, by: &ID3D11Buffer, count: usize) -> Result<Vec<T>, String> {
        let value = {
            let c = self.gpu.context()?;
            unsafe { c.CopyResource(by, &buf.buf) };
            self.wait.signal(&c).map_err(|e| format!("a fence: {e}"))?
        };
        if !self.wait.done(self.gpu, value, Duration::from_secs(10))? {
            return Err("what was baked didn't come back in ten seconds".into());
        }
        let c = self.gpu.context()?;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe { c.Map(by, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }.map_err(|e| format!("reading it: {e}"))?;
        // SAFETY: mapped for reading, `count` `T`s long, till it's unmapped below.
        let out = unsafe { std::slice::from_raw_parts(mapped.pData.cast::<T>(), count) }.to_vec();
        unsafe { c.Unmap(by, 0) };
        Ok(out)
    }
}

/// Nothing left bound to the compute stage: the TVs' drawing finds it as it left it.
unsafe fn unbind(c: &ID3D11DeviceContext, views: u32) {
    let none: Vec<Option<ID3D11ShaderResourceView>> = vec![None; views as usize];
    let no_uavs: [Option<ID3D11UnorderedAccessView>; 3] = [None, None, None];
    unsafe {
        c.CSSetShaderResources(0, Some(&none));
        c.CSSetUnorderedAccessViews(0, 3, Some(no_uavs.as_ptr()), None);
        c.CSSetShader(None::<&ID3D11ComputeShader>, None);
    }
}

/// The light for `light` (`key`) baked on `gpu` (a device of its own on the card the TVs draw with, `bake`), as `plan` says, resting `rest` (as a part of each slice's
/// time) between slices, shown meanwhile as `showing` has it: none if there's no card to bake on, or anything fails (said, once a run).
pub(super) fn bake(p: &Prep, key: Key, light: &Light, plan: Plan, rest: f32, showing: &mut Showing) -> Option<Lightmaps> {
    if gpu::forced_cpu() {
        return None;
    }
    let held = straight::held()?;
    if gpu::usable(&held).is_err() {
        return None;
    }
    // On a device of its own, beside the sets', let go after: the sets' would keep what the driver held on to of the bake's (~113 MB of
    // the card's) for as long as there's a set; and the bake never waits on the sets' frames for their device's lock, nor they on it.
    let own = match straight::beside(&held) {
        Ok(own) => own,
        Err(e) => {
            said(&format!("Number One: the skate park's light couldn't be baked on the graphics card, so the processor bakes it: {e}"));
            return None;
        }
    };
    drop(held);
    let baked = bake_on(&own, p, key, light, plan, rest, showing);
    own.trim();
    match baked {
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
pub(super) fn bake_on(gpu: &Gpu, p: &Prep, key: Key, light: &Light, plan: Plan, rest: f32, showing: &mut Showing) -> Result<(Lightmaps, Duration), String> {
    #[cfg(not(test))]
    let kept = pms_draw::shaders_kept();
    #[cfg(test)]
    let kept = std::env::var_os("PMS_SHADERS").map(std::path::PathBuf::from);
    let d = gpu.device();
    let made = |afresh: bool| -> Result<Vec<ID3D11ComputeShader>, String> {
        let blobs = gpu::kept_shaders(include_str!("card.hlsl"), "skate-light", kept.as_deref(), &STAGES, afresh)?;
        blobs
            .iter()
            .map(|b| {
                let mut s = None;
                unsafe { d.CreateComputeShader(b, None, Some(&mut s)) }.map_err(|e| format!("a shader: {e}"))?;
                s.ok_or_else(|| "a shader".to_string())
            })
            .collect()
    };
    // What's kept that the device won't have (a damaged file, or one from another driver) is compiled again, once, and kept instead.
    let shaders = match made(false) {
        Ok(shaders) => shaders,
        Err(e) if kept.is_some() => {
            crate::log(format!("PTV's light: its kept shaders won't do ({e}): compiled again"));
            made(true)?
        }
        Err(e) => return Err(e),
    };
    let park = park(gpu, p)?;
    let consts = gpu::buffer(d, size_of::<Consts>() as u32, D3D11_USAGE_DEFAULT, windows::Win32::Graphics::Direct3D11::D3D11_BIND_CONSTANT_BUFFER, 0, None).map_err(|e| format!("its constants: {e}"))?;
    let wait = Wait::new(gpu).map_err(|e| format!("a fence: {e}"))?;
    let (texels, worked_through) = (p.texels.len(), p.order.len());
    let probes = LAID.probes.len() * 6;
    let mut b = Bake { gpu, shaders, park, consts, wait, slice: SLICE.0, most: SLICE.2, worked: Duration::ZERO, rest, clock: Clock::new(gpu) };
    // The light so far, from what there was before; what's come straight, and what's bounced.
    let lit = structured::<[f32; 4]>(gpu, &[], texels, true)?;
    let straight = structured::<[f32; 4]>(gpu, &[], texels, true)?;
    let bounced = structured::<[f32; 4]>(gpu, &[], texels, true)?;
    {
        let before: Vec<[f32; 4]> = showing.before(p).iter().map(|l| [l[0], l[1], l[2], 0.0]).collect();
        let c = gpu.context()?;
        let none = [0.0f32; 4];
        unsafe {
            c.UpdateSubresource(&lit.buf, 0, None, before.as_ptr().cast(), 0, 0);
            for b in [&straight, &bounced] {
                if let Some(uav) = &b.uav {
                    c.ClearUnorderedAccessViewFloat(uav, &none);
                }
            }
        }
    }
    let stands: Vec<[f32; 4]> = LAID.probes.iter().map(|p| [p[0], p[1], p[2], 0.0]).collect();
    let stands = structured(gpu, &stands, stands.len(), false)?;
    let probes_out = structured::<[f32; 4]>(gpu, &[], probes, true)?;
    let (by_texels, by_probes) = (staging::<[f32; 4]>(gpu, texels)?, staging::<[f32; 4]>(gpu, probes)?);
    // What's shown meanwhile, packed by the card as it's drawn; over the light there was, where there was.
    let packed = structured::<u32>(gpu, &[], texels, true)?;
    let by_packed = staging::<u32>(gpu, texels)?;
    let old = showing.old.as_ref().map(|o| structured::<u32>(gpu, &o.light, texels, false)).transpose()?;
    let six = |w: Vec<[f32; 3]>| -> Vec<[[f32; 3]; 6]> { w.as_chunks::<6>().0.to_vec() };
    let over = Over::of(light);
    let mut c = Consts {
        sun: [over.sun.0[0], over.sun.0[1], over.sun.0[2], over.sun.1],
        earth: [over.earth.0[0], over.earth.0[1], over.earth.0[2], over.earth.1],
        sky: over.sky,
        no_map: over.no_map,
        lamps: over.lamps,
        tile_count: b.park.tiles,
        lamp_count: b.park.lamps,
        ..Consts::default()
    };
    // With no light from before, the lights' own first, out over the park; then the rounds, each slice of one added to the light as
    // it's done.
    let fresh = showing.old.is_none();
    let first = u32::from(fresh);
    for turn in 0..plan.rounds + first {
        let alone = turn < first;
        let r = turn - if alone { 0 } else { first };
        if r >= ENOUGH && b.worked > plan.most {
            break;
        }
        // The rounds past `plan.far`, the park's and what's round it alone.
        let worked_through = if alone || r < plan.far { worked_through } else { p.near.min(worked_through) };
        let (at, from, to) = if alone { (At::Straight, 0.03, 0.1) } else { at_round(r, plan.rounds, fresh) };
        super::reached(at, from, to);
        (c.round, c.rays, (c.much, c.more)) = (r, if alone { 0 } else { plan.rays }, counts(r));
        (c.from, c.till) = (0, 0);
        let step = showing.steps(turn as usize).map(|n| worked_through.div_ceil(n).max(1) as u32);
        b.most = step.unwrap_or(SLICE.2);
        let mut stepped = 0;
        while b.slice(worked_through as u32, &mut c, &|b, ctx, k| {
            b.hand(ctx, ROUND, [Some(&lit), None, None], [Some(&straight), Some(&bounced), None], k);
            b.hand(ctx, SUM, [Some(&straight), Some(&bounced), None], [Some(&lit), None, None], k);
        })? {
            let part = c.till as f32 / worked_through.max(1) as f32;
            super::on_with_it(part);
            let done = from + (to - from) * part;
            // One that goes out in steps is shown at each.
            if step.is_some_and(|s| c.till / s == stepped && c.till < worked_through as u32) {
                continue;
            }
            stepped = step.map_or(0, |s| c.till / s);
            if showing.due(turn as usize, done) {
                let mut k = Consts { much: showing.blend(done), over: u32::from(old.is_some()), ..c };
                b.whole(PACK, texels as u32, [Some(&lit), None, old.as_ref()], [None, None, Some(&packed)], &mut k)?;
                let light = b.back_as::<u32>(&packed, &by_packed, texels)?;
                let mut k = Consts { rays: PROBE_MEANWHILE, ..c };
                b.pass(PROBE, probes as u32, [Some(&lit), Some(&stands), None], &probes_out, &mut k)?;
                showing.show_packed(light, Some(six(b.back(&probes_out, &by_probes, probes)?)), done);
            }
        }
    }
    super::reached(At::Round, 0.96, 1.0);
    // What's bounced, smoothed (through the light's own buffer, and back); then the light; then the probes, from what's baked.
    for k in 0..plan.smooth {
        let (from, to) = if k % 2 == 0 { (&bounced, &lit) } else { (&lit, &bounced) };
        b.pass(SMOOTH, texels as u32, [Some(from), None, None], to, &mut c)?;
    }
    if plan.smooth % 2 == 1 {
        let value = {
            let ctx = gpu.context()?;
            unsafe { ctx.CopyResource(&bounced.buf, &lit.buf) };
            b.wait.signal(&ctx).map_err(|e| format!("a fence: {e}"))?
        };
        b.wait.done(gpu, value, Duration::from_secs(10))?;
    }
    b.pass(SUM, worked_through as u32, [Some(&straight), Some(&bounced), None], &lit, &mut c)?;
    c.rays = plan.probe;
    b.pass(PROBE, probes as u32, [Some(&lit), Some(&stands), None], &probes_out, &mut c)?;
    let mut light_back = b.back(&lit, &by_texels, texels)?;
    super::weld(p, &mut light_back);
    let probes_back = six(b.back(&probes_out, &by_probes, probes)?);
    let number = GEN.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1;
    Ok((Lightmaps::of(number, key, light_back, probes_back), b.worked))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the card packs to show (`pack_cs`) is the light as the processor packs it (light.rs's `pack` of gi.rs's `film` and `encode`), bit
    /// for bit or a step of its last bit off where `pow`s differ, and over light from before as `Showing::show` blends it.
    #[test]
    fn the_card_packs_light_as_the_processor_does() {
        let gpu = straight::warp().expect("Windows' software device");
        let blobs = gpu::kept_shaders(include_str!("card.hlsl"), "skate-light", None, &STAGES, false).expect("compiled");
        let d = gpu.device();
        let shaders = blobs.iter().map(|b| { let mut s = None; unsafe { d.CreateComputeShader(b, None, Some(&mut s)) }.expect("a shader"); s.expect("a shader") }).collect();
        let park = Park { views: Vec::new(), tiles: 0, lamps: 0 };
        let consts = gpu::buffer(d, size_of::<Consts>() as u32, D3D11_USAGE_DEFAULT, windows::Win32::Graphics::Direct3D11::D3D11_BIND_CONSTANT_BUFFER, 0, None).expect("constants");
        let mut b = Bake { gpu: &gpu, shaders, park, consts, wait: Wait::new(&gpu).expect("a fence"), slice: SLICE.0, most: SLICE.2, worked: Duration::ZERO, rest: 0.0, clock: None };
        // Light from none to past the most that's kept, every way between, and every channel's own.
        let n = 4096;
        let light: Vec<[f32; 3]> = (0..n).map(|i| { let k = |j: u32| super::super::dice(i, j, 77); [k(0).powi(3) * 70000.0 * if i % 7 == 0 { 0.0 } else { 1.0 }, k(1).powi(5) * 4.0, k(2) * 1e-4] }).collect();
        let old: Vec<u32> = (0..n).map(|i| pms_draw::light::pack([super::super::dice(i, 3, 78); 3])).collect();
        let lit = structured(&gpu, &light.iter().map(|c| [c[0], c[1], c[2], 0.0]).collect::<Vec<_>>(), n as usize, false).expect("lit");
        let olds = structured(&gpu, &old, n as usize, false).expect("old");
        let packed = structured::<u32>(&gpu, &[], n as usize, true).expect("packed");
        let by = staging::<u32>(&gpu, n as usize).expect("staging");
        // The park's views aren't there: the light and the old are bound where pack_cs reads them, t13 and t15.
        let none = structured::<u32>(&gpu, &[0], 1, false).expect("nothing");
        b.park.views = vec![none.srv.clone(); 13];
        for (over, much) in [(false, 1.0f32), (true, 0.0), (true, 0.37)] {
            let mut c = Consts { much, over: u32::from(over), ..Consts::default() };
            b.whole(PACK, n, [Some(&lit), None, Some(&olds)], [None, None, Some(&packed)], &mut c).expect("packed on the card");
            let card = b.back_as::<u32>(&packed, &by, n as usize).expect("read back");
            let mut off = 0;
            for (i, (got, c)) in card.iter().zip(&light).enumerate() {
                let mut want = c.map(|x| super::super::film(super::super::encode(x)));
                if over {
                    let o = pms_draw::light::unpack(old[i]);
                    want = std::array::from_fn(|k| o[k] + (want[k] - o[k]) * much);
                }
                let want = pms_draw::light::pack(want);
                let (g, w) = (pms_draw::light::unpack(*got), pms_draw::light::unpack(want));
                // The same exponent and each channel within a step, or the next exponent up (a value on the edge between them).
                let near = (0..3).all(|k| (g[k] - w[k]).abs() <= 1.01 * f32::from_bits((103 + (want >> 27).max(got >> 27)) << 23));
                off += usize::from(*got != want);
                assert!(near, "texel {i} ({c:?}, over {over}): the card's {g:?}, the processor's {w:?}");
            }
            assert!(off * 50 < n as usize, "{off} of {n} texels packed otherwise by the card (over {over})");
        }
    }
}
