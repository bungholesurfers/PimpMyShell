//! The stage's light and the arena's cube map for P&D's musical, on the graphics card (pms-livinginabox's musical: card.rs,
//! bake.wgsl, jacket.wgsl): plain rays through a tree in compute, on any card Vulkan has, with or without ray tracing cores. The
//! daemon asks for them after the jacket's room, `--stage` or `--arena` on the command line, and nothing on stdin: they're made of
//! the sets alone, nothing from outside. It says on stdout which card, as the room's tracing does (`device compute ...`), then
//! `progress` lines (receivers or texels done as texels, and rays), and once it's done `stage <bytes>` and the stage's file, or
//! `arena <bytes>` and the arena's; `unable <why>` if there's no card to do it on, `failed <why>` if the card failed it.

use super::{DISPATCH, RACING, card, progressed, say, storage};
use pms_livinginabox as room;
use room::Progress;
use room::musical::stage::{Bake, Gatherer, Numbers, SOURCES};
use room::musical::{card as layout, jacket};
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Which it's asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Stage,
    Arena,
}

/// What it's asked for on its command line, if it's one of these.
pub fn asked() -> Option<Asked> {
    std::env::args().find_map(|a| match a.as_str() {
        "--stage" => Some(Asked::Stage),
        "--arena" => Some(Asked::Arena),
        _ => None,
    })
}

/// Does what's asked, says what's said above, and ends.
pub fn main(asked: Asked) -> ! {
    let watched = std::env::args().any(|a| a == "--watched");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::VULKAN, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let Some(adapter) = card(&instance) else {
        say("unable no graphics card with Vulkan");
        std::process::exit(3);
    };
    let info = adapter.get_info();
    say(&format!("device compute {} {}", if info.vendor == RACING { "nvidia" } else { "other" }, info.name.trim()));
    let progress = Progress::default();
    let done = AtomicBool::new(false);
    let made = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Acquire) {
                // Nobody's listening: there's no one to make it for.
                if writeln!(std::io::stdout().lock(), "{}", progressed(&progress)).is_err() {
                    std::process::exit(1);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let made = Gpu::new(&adapter, watched).and_then(|gpu| match asked {
            Asked::Stage => stage(gpu, Numbers::FULL, &progress).map(|s| s.file()),
            Asked::Arena => arena(&gpu, &progress),
        });
        done.store(true, Ordering::Release);
        made
    });
    match made {
        Ok(bytes) => {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{}", progressed(&progress));
            let _ = writeln!(out, "{} {}", if asked == Asked::Stage { "stage" } else { "arena" }, bytes.len());
            let _ = out.write_all(&bytes);
            let _ = out.flush();
            std::process::exit(0);
        }
        Err(why) => {
            say(&format!("failed {why}"));
            std::process::exit(1);
        }
    }
}

/// The card's device, for compute alone; and whether somebody's watching (if not, the card's left to whatever else wants it half
/// the time).
pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    watched: bool,
}

/// What a binding is: the job, something only read, or what's written.
#[derive(Clone, Copy)]
enum Kind {
    Job,
    Read,
    Write,
}

impl Gpu {
    pub fn new(adapter: &wgpu::Adapter, watched: bool) -> Result<Gpu, String> {
        let limits = wgpu::Limits { max_storage_buffer_binding_size: adapter.limits().max_storage_buffer_binding_size, ..wgpu::Limits::default() };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("NOVIDEO's stage"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
            default_queue: Default::default(),
        }))
        .map_err(|e| format!("the graphics card: {e}"))?;
        device.on_uncaptured_error(Arc::new(|e: wgpu::Error| {
            say(&format!("failed the graphics card: {}", e.to_string().replace('\n', " ")));
            std::process::exit(1);
        }));
        device.set_device_lost_callback(|reason, why| {
            if reason == wgpu::DeviceLostReason::Unknown {
                say(&format!("failed the graphics card was lost: {}", why.replace('\n', " ")));
                std::process::exit(1);
            }
        });
        Ok(Gpu { device, queue, watched })
    }

    /// The shader `source`'s entry points `entries`, each a pipeline, and its bindings (`kinds`, from 0) bound to `buffers`.
    fn pipelines(&self, source: String, entries: &[&str], kinds: &[Kind], buffers: &[&wgpu::Buffer]) -> (Vec<wgpu::ComputePipeline>, wgpu::BindGroup) {
        let entry = |binding: usize, kind: &Kind| wgpu::BindGroupLayoutEntry {
            binding: binding as u32,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: match kind {
                Kind::Job => wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                Kind::Read | Kind::Write => wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: matches!(kind, Kind::Read) }, has_dynamic_offset: false, min_binding_size: None },
            },
            count: None,
        };
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &kinds.iter().enumerate().map(|(b, k)| entry(b, k)).collect::<Vec<_>>() });
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("musical"), source: wgpu::ShaderSource::Wgsl(source.into()) });
        let pipeline_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipelines = entries.iter().map(|e| self.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(e), layout: Some(&pipeline_layout), module: &module, entry_point: Some(e), compilation_options: Default::default(), cache: None })).collect();
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &buffers.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect::<Vec<_>>() });
        (pipelines, bind)
    }

    /// One dispatch of `groups` groups, its job `job`, waited for: how long it took. Nobody watching, the card's then left alone as
    /// long again.
    fn run(&self, pipeline: &wgpu::ComputePipeline, bind: &wgpu::BindGroup, job_buffer: &wgpu::Buffer, job: [u32; 8], groups: u32) -> Result<Duration, String> {
        self.queue.write_buffer(job_buffer, 0, &job.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>());
        let began = Instant::now();
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.dispatch_workgroups(groups, 1, 1);
        }
        self.queue.submit([enc.finish()]);
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("the graphics card: {e}"))?;
        let took = began.elapsed();
        if !self.watched {
            std::thread::sleep(took);
        }
        Ok(took)
    }

    /// `len` bytes of `from` from `at`, as floats, once the card's done what it's been given.
    fn read(&self, from: &wgpu::Buffer, at: u64, len: u64) -> Result<Vec<f32>, String> {
        let back = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: len, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(from, at, &back, 0, len);
        self.queue.submit([enc.finish()]);
        back.map_async(wgpu::MapMode::Read, .., |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("the graphics card: {e}"))?;
        let got = back.get_mapped_range(..).map_err(|e| format!("the graphics card: {e}"))?.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        back.unmap();
        Ok(got)
    }

    fn empty(&self, len: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: len, usage, mapped_at_creation: false })
    }
}

fn floats<const N: usize>(v: &[[f32; N]]) -> Vec<u8> {
    v.iter().flatten().flat_map(|f| f.to_le_bytes()).collect()
}

/// How many of the next dispatch's: as many as take about `DISPATCH`, by how long `count` took, from `least` to `most`.
fn next(count: u32, took: Duration, least: u32, most: u32) -> u32 {
    let k = DISPATCH.as_secs_f64() / took.as_secs_f64().max(1e-4);
    ((f64::from(count) * k.clamp(0.5, 2.0)) as u32).clamp(least, most)
}

/// The bake's gathering on the card (bake.wgsl): a group a receiver, as many groups a dispatch as take about `DISPATCH`.
struct OnCard<'a> {
    gpu: Gpu,
    direct: wgpu::ComputePipeline,
    gather: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
    job: wgpu::Buffer,
    light: wgpu::Buffer,
    out: wgpu::Buffer,
    emitters: u32,
    count: u32,
    progress: &'a Progress,
}

impl OnCard<'_> {
    /// Receivers `from..to` through `pipeline`, a dispatch after another, counted as `rays` rays each: what they wrote.
    fn pass(&mut self, direct: bool, from: usize, to: usize, bounce: u32, side: u32, rays: u64) -> Result<Vec<f32>, String> {
        let mut at = from;
        while at < to {
            if self.progress.stop.load(Ordering::Relaxed) {
                return Err("stopped".into());
            }
            let count = self.count.min((to - at) as u32);
            let pipeline = if direct { &self.direct } else { &self.gather };
            let took = self.gpu.run(pipeline, &self.bind, &self.job, [at as u32, count, bounce, side, self.emitters, 0, 0, 0], count)?;
            self.count = next(count, took, 16, 16_384);
            self.progress.texels.fetch_add(u64::from(count), Ordering::Relaxed);
            self.progress.rays.fetch_add(u64::from(count) * rays, Ordering::Relaxed);
            at += count as usize;
        }
        let each = (layout::OUT_EACH * 4) as u64;
        self.gpu.read(&self.out, from as u64 * each, (to - from) as u64 * each)
    }
}

impl Gatherer for OnCard<'_> {
    fn direct(&mut self, bake: &Bake) -> Result<Vec<[f32; SOURCES]>, String> {
        let out = self.pass(true, 0, bake.receivers(), 0, 0, bake.points())?;
        Ok(out.chunks(layout::OUT_EACH).map(|c| std::array::from_fn(|s| c[s])).collect())
    }

    fn gather(&mut self, _: &Bake, from: usize, to: usize, pass: u32, side: u32, light: &[[[f32; 3]; SOURCES]]) -> Result<Vec<([[f32; 3]; SOURCES], u32)>, String> {
        self.gpu.queue.write_buffer(&self.light, 0, &light.iter().flatten().flatten().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>());
        let out = self.pass(false, from, to, pass, side, u64::from(side * side))?;
        Ok(out.chunks(layout::OUT_EACH).map(|c| (std::array::from_fn(|s| std::array::from_fn(|k| c[s * 3 + k])), c[15] as u32)).collect())
    }
}

/// The stage baked on the card, `numbers`' way.
pub fn stage(gpu: Gpu, numbers: Numbers, progress: &Progress) -> Result<room::musical::stage::Stage, String> {
    let bake = Bake::new(numbers);
    let scene = layout::ForBake::of(&bake);
    let read = wgpu::BufferUsages::STORAGE;
    let job = gpu.empty(32, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
    let nodes = storage(&gpu.device, &floats(&scene.nodes), read);
    let tris = storage(&gpu.device, &floats(&scene.tris), read);
    let hits = storage(&gpu.device, &floats(&scene.hits), read);
    let tiles = storage(&gpu.device, &scene.tiles.iter().flatten().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>(), read);
    let receivers = storage(&gpu.device, &floats(&scene.receivers), read);
    let emitters = storage(&gpu.device, &floats(&scene.emitters), read);
    let light = gpu.empty((bake.texels() * SOURCES * 3 * 4) as u64, read | wgpu::BufferUsages::COPY_DST);
    let out = gpu.empty((bake.receivers() * layout::OUT_EACH * 4) as u64, read | wgpu::BufferUsages::COPY_SRC);
    let kinds = [Kind::Job, Kind::Read, Kind::Read, Kind::Read, Kind::Read, Kind::Read, Kind::Read, Kind::Read, Kind::Write];
    let (mut pipelines, bind) = gpu.pipelines(layout::bake_source(), &["direct", "gather"], &kinds, &[&job, &nodes, &tris, &hits, &tiles, &receivers, &emitters, &light, &out]);
    let (gather, direct) = (pipelines.remove(1), pipelines.remove(0));
    let mut on = OnCard { gpu, direct, gather, bind, job, light, out, emitters: scene.emitters(), count: 64, progress };
    room::musical::stage::baked(&bake, &mut on)
}

/// The arena's cube map traced on the card (jacket.wgsl), its texels a thread each, `jacket::LOOKS` by as many looks: its file.
pub fn arena(gpu: &Gpu, progress: &Progress) -> Result<Vec<u8>, String> {
    let size = room::SIZE_ACROSS;
    let texels = (6 * size * size) as u32;
    let scene = layout::ForArena::of(&jacket::Arena::new());
    let read = wgpu::BufferUsages::STORAGE;
    let job = gpu.empty(32, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
    let nodes = storage(&gpu.device, &floats(&scene.nodes), read);
    let tris = storage(&gpu.device, &floats(&scene.tris), read);
    let surfaces = storage(&gpu.device, &floats(&scene.surfaces), read);
    let spots = storage(&gpu.device, &floats(&scene.spots), read);
    let leds = storage(&gpu.device, &floats(&scene.leds), read);
    let sums = storage(&gpu.device, &vec![0u8; texels as usize * 16], read | wgpu::BufferUsages::COPY_SRC);
    let kinds = [Kind::Job, Kind::Read, Kind::Read, Kind::Read, Kind::Read, Kind::Read, Kind::Write];
    let (pipelines, bind) = gpu.pipelines(layout::arena_source(), &["look"], &kinds, &[&job, &nodes, &tris, &surfaces, &spots, &leds, &sums]);
    let rays = 1 + u64::from(scene.spots());
    let mut count = 4096u32;
    for b in 0..jacket::LOOKS {
        for a in 0..jacket::LOOKS {
            let (fa, fb) = ((a as f32 + 0.5) / jacket::LOOKS as f32, (b as f32 + 0.5) / jacket::LOOKS as f32);
            let mut at = 0;
            while at < texels {
                let n = count.min(texels - at);
                let took = gpu.run(&pipelines[0], &bind, &job, [at, n, fa.to_bits(), fb.to_bits(), size as u32, scene.spots(), 0, 0], n.div_ceil(layout::A_GROUP))?;
                count = next(n, took, 1024, 1 << 20) / layout::A_GROUP * layout::A_GROUP;
                progress.texels.fetch_add(u64::from(n), Ordering::Relaxed);
                progress.rays.fetch_add(u64::from(n) * rays, Ordering::Relaxed);
                at += n;
            }
        }
    }
    let got = gpu.read(&sums, 0, u64::from(texels) * 16)?;
    let (rgb, weight): (Vec<[f32; 3]>, Vec<f32>) = got.chunks(4).map(|c| ([c[0], c[1], c[2]], c[3])).unzip();
    let cube = room::cube::Cube::of_sums(size, 3, rgb.concat(), weight).ok_or("the arena's sums came back the wrong size")?;
    Ok(jacket::finished(cube))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both shaders read and check as wgpu reads them.
    #[test]
    fn the_musicals_shaders_read_and_check() {
        for source in [layout::bake_source(), layout::arena_source()] {
            let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        }
    }

    /// On this PC's card, if it has one: a small bake comes out as the processor's does, about; and the arena's map is whole and
    /// about as the processor traces it. Times both at the real size.
    #[test]
    #[ignore = "needs a graphics card; run by hand"]
    fn bench_the_stage_and_the_arena_on_the_card() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::VULKAN, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let Some(adapter) = card(&instance) else {
            eprintln!("no graphics card");
            return;
        };
        eprintln!("on {}", adapter.get_info().name);
        let small = Numbers::SMALL;
        let on_card = stage(Gpu::new(&adapter, true).unwrap(), small, &Progress::default()).unwrap();
        let on_cpu = room::musical::stage::bake(small, 4, &Progress::default()).unwrap();
        for (l, (a, b)) in on_card.layers.iter().zip(&on_cpu.layers).enumerate() {
            let grey = |v: &[[f32; 3]]| v.iter().map(|c| f64::from(c[0] + c[1] + c[2])).sum::<f64>() / v.len() as f64;
            let (ga, gb) = (grey(a), grey(b));
            eprintln!("layer {l}: card {ga:.4}, processor {gb:.4}");
            assert!((ga - gb).abs() <= 0.03 * gb.max(1e-3), "layer {l} differs: {ga} against {gb}");
        }
        let progress = Progress::default();
        let began = Instant::now();
        let full = stage(Gpu::new(&adapter, true).unwrap(), Numbers::FULL, &progress).unwrap();
        eprintln!("the stage on the card: {:.2} s, {} M rays", began.elapsed().as_secs_f64(), progress.rays.load(Ordering::Relaxed) / 1_000_000);
        assert!(room::musical::stage::Stage::read(&full.file()).is_some());
        let progress = Progress::default();
        let began = Instant::now();
        let file = arena(&Gpu::new(&adapter, true).unwrap(), &progress).unwrap();
        eprintln!("the arena on the card: {:.2} s, {} M rays", began.elapsed().as_secs_f64(), progress.rays.load(Ordering::Relaxed) / 1_000_000);
        assert!(jacket::is_whole(&file));
        let size = room::SIZE_ACROSS;
        let cpu = jacket::trace(4, &Progress::default(), &|_, _, _| {}).unwrap();
        let (a, b) = (room::cube::unfolded(&file, size).unwrap(), room::cube::unfolded(&cpu, size).unwrap());
        let off = a.iter().zip(&b).map(|(x, y)| f64::from(x.abs_diff(*y))).sum::<f64>() / a.len() as f64;
        eprintln!("the arena's map off the processor's by {off:.3} a channel");
        assert!(off < 1.0, "the card's arena isn't the processor's: {off}");
    }
}
