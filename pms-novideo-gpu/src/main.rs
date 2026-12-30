//! NOVIDEO's tracer on the graphics card, for the daemon (pms/src/novideo.rs): the room Jetsung Wang's jacket reflects, path
//! traced on the card (pms-livinginabox's gpu.rs and trace.wgsl), by its ray tracing cores where it has them (Vulkan's ray
//! queries, through wgpu), by its compute where it hasn't. The photons for the caustics it fires on the processor first, as
//! pms-novideo does. It's given Lena as the walls show her (`pms_livinginabox::lena_rgb`'s bytes, which pms-novideo read from
//! her TIFF in its stricter sandbox), never her file: it draws, so it can't have win32k switched off, and its sandbox is an
//! AppContainer, not an LPAC, in which the card's Vulkan driver doesn't load.
//!
//! It's given Lena's bytes on stdin, all of them, and stdin closed; and `--watched` on its command line as pms-novideo is
//! (and, to try how a card without ray tracing cores does on one with them, `--no-cores`: the daemon never says it). It
//! says on stdout, first, which card it traces on,
//!
//!   device <query, it has ray queries; compute, it hasn't> <nvidia, or other> <the card's name>
//!
//! With ray queries, it then proves its ray tracing cores before it's said they trace (`probe`), with the same rays through the
//! cores and through the shaders' own sums, timed: the teapot alone (the cores meeting triangles, and meeting them as the shaders
//! do), and everything in the room (how much quicker they make the trace's every ray). Only if they meet the teapot much the
//! quicker (`PROVEN`), as often, and the room quicker too, does it trace with them; and it says which, and the times,
//!
//!   cores <yes, or no> <µs, the teapot through the cores> <through the shaders> <rays> <met through the cores> <through the
//!     shaders> <µs, the room through the cores> <through the shaders>
//!
//! or `unable <why>`, if there's no card it can trace on (one Vulkan has, not one in software), for pms-novideo to trace it
//! instead. Then as pms-novideo says it: `progress` lines, `row` lines (each the whole of the map and the photograph as it
//! stands, every so often, rather than row by row), and the room, its photograph and Lena; or `failed <why>`.
//!
//! Watched on another maker's card, it takes its rounds or 30 s, whichever's first (at least the processor's `ROUNDS`): that's
//! all the time such a card's given. Watched, on an NVIDIA card (`RACING`), it races the processor: the processor traces the same room alongside it, on every
//! thread but one, till the card's done its rounds (and only them: the race is to them, not to a time). How it's going, every
//! so often, and once more as the card's done,
//!
//!   race <ms since they started> <the card's rays since> <the processor's rays> <its texels> <its pixels> <its threads>
//!
//! What the processor traced is dropped: it was only racing.
//!
//! With `--stage` or `--arena` on its command line, and nothing on stdin, it makes the stage's light or the arena's cube map
//! for P&D's musical instead (musical.rs).
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod cpu;
mod musical;

use pms_livinginabox as room;
use room::Progress;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use wgpu::util::DeviceExt;

/// How long a dispatch is made to take, about: long enough that the card's busy, short enough that Windows' desktop goes on
/// being drawn between them, and far from the two seconds after which Windows takes the card back from a program.
const DISPATCH: Duration = Duration::from_millis(12);
/// How often the window's shown the room and the photograph as they stand.
const SHOW_EVERY: Duration = Duration::from_millis(750);
/// Texels and pixels a group of the card's threads (`pms_livinginabox::gpu`'s).
const TEXELS_A_GROUP: u32 = room::gpu::TEXELS_A_GROUP as u32;
const PIXELS_A_GROUP: u32 = room::gpu::PIXELS_A_GROUP as u32;
/// The fewest texels or pixels a dispatch: below that, a dispatch is mostly the card waiting on its threads' longest paths.
const LEAST: u32 = 2048;
/// The cards the processor races (Vulkan's vendor ID for them): NOVIDEO's own kind. Any other kind traces as long as one with
/// the window up does (`Effort::watched`), and nobody races it.
const RACING: u32 = 0x10DE;
/// How many rays the probe sends at the teapot each time, and how much quicker the ray tracing cores must meet them than the
/// tree walked in compute does, to be said to trace: by far, as hardware for it is, not by what the clocks might give either way.
const PROBE_RAYS: u32 = 3_000_000;
const PROVEN: f64 = 1.5;

fn main() {
    // Tried by a version about to be switched to (pms's rehearsal.rs): it's here, and that's all.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--rehearse") {
        std::process::exit(61);
    }
    if let Some(asked) = musical::asked() {
        musical::main(asked);
    }
    let mut shown = Vec::new();
    let want = room::LENA_PIXELS * room::LENA_PIXELS * 3;
    let read = std::io::stdin().lock().take(want as u64 + 1).read_to_end(&mut shown);
    if read.is_err() || shown.len() != want {
        say(&format!("failed Lena of {} bytes, not {want}", shown.len()));
        std::process::exit(1);
    }
    let watched = std::env::args().any(|a| a == "--watched");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::VULKAN, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let Some(adapter) = card(&instance) else {
        say("unable no graphics card with Vulkan");
        std::process::exit(3);
    };
    let query = adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) && !std::env::args().any(|a| a == "--no-cores");
    let info = adapter.get_info();
    let racing = watched && info.vendor == RACING;
    say(&format!("device {} {} {}", if query { "query" } else { "compute" }, if info.vendor == RACING { "nvidia" } else { "other" }, info.name.trim()));
    let progress = Progress::default();
    // Racing, the card's thread on a core of its own, and a racer on each logical processor of the others (cpu.rs).
    let plan = racing.then(cpu::plan).flatten();
    let threads = plan.as_ref().map_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)), |p| p.racers.len());
    let race = Race { progress: Progress::default(), threads, began: OnceLock::new(), ended: OnceLock::new() };
    let done = AtomicBool::new(false);
    let traced = std::thread::scope(|scope| {
        scope.spawn(|| {
            if let Some(p) = &plan {
                cpu::pin(&p.card);
            }
            while !done.load(Ordering::Acquire) {
                let mut said = writeln!(std::io::stdout().lock(), "{}", progressed(&progress));
                if said.is_ok() && racing && let Some(line) = race.said(&progress) {
                    said = writeln!(std::io::stdout().lock(), "{line}");
                }
                // Nobody's listening: there's no one to trace it for.
                if said.is_err() {
                    std::process::exit(1);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let traced = trace(&adapter, query, &shown, watched, info.vendor == RACING, racing.then_some(&race), plan.as_ref(), &progress);
        done.store(true, Ordering::Release);
        traced
    });
    let traced = match traced {
        Ok(traced) => traced,
        Err(why) => {
            say(&format!("failed {why}"));
            std::process::exit(1);
        }
    };
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", progressed(&progress));
    if let Some(line) = racing.then(|| race.said(&progress)).flatten() {
        let _ = writeln!(out, "{line}");
    }
    for (what, bytes) in [("room", &traced.room), ("photo", &traced.photo), ("lena", &traced.lena)] {
        let _ = writeln!(out, "{what} {}", bytes.len());
        let _ = out.write_all(bytes);
    }
    let _ = out.flush();
}

fn say(line: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{line}");
}

/// The processor racing the card: how far it's got, on how many threads, since when; and, once the card's done, when that was
/// and how far the processor had got then (its rays, texels and pixels).
struct Race {
    progress: Progress,
    threads: usize,
    began: OnceLock<Instant>,
    ended: OnceLock<(u64, [u64; 3])>,
}

impl Race {
    /// How far the processor's got: its rays, texels and pixels.
    fn got(&self) -> [u64; 3] {
        let p = &self.progress;
        [p.rays.load(Ordering::Relaxed), p.texels.load(Ordering::Relaxed), p.pixels.load(Ordering::Relaxed)]
    }

    /// The card's done: the processor's where it is, and it stops.
    fn end(&self) {
        if let Some(began) = self.began.get() {
            let _ = self.ended.set((began.elapsed().as_millis() as u64, self.got()));
        }
        self.progress.stop.store(true, Ordering::Release);
    }

    /// How it's going, as the window's told (`race`), once it's begun; once it's ended, as it was then. The card's rays are all
    /// since they started: it casts none before its rounds.
    fn said(&self, card: &Progress) -> Option<String> {
        let began = self.began.get()?;
        let (ms, [rays, texels, pixels]) = match self.ended.get() {
            Some(ended) => *ended,
            None => (began.elapsed().as_millis() as u64, self.got()),
        };
        Some(format!("race {ms} {} {rays} {texels} {pixels} {}", card.rays.load(Ordering::Relaxed), self.threads))
    }
}

fn progressed(p: &Progress) -> String {
    format!("progress {} {} {} {}", p.photons.load(Ordering::Relaxed), p.texels.load(Ordering::Relaxed), p.rays.load(Ordering::Relaxed), p.pixels.load(Ordering::Relaxed))
}

/// The card to trace on: one with ray tracing cores before one without, a card of its own before one in the processor's chip;
/// never one Vulkan has in software (pms-novideo traces on the processor better).
fn card(instance: &wgpu::Instance) -> Option<wgpu::Adapter> {
    let rank = |a: &wgpu::Adapter| {
        let kind = match a.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu => 2,
            wgpu::DeviceType::IntegratedGpu => 1,
            _ => 0,
        };
        (a.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY), kind)
    };
    pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN))
        .into_iter()
        .filter(|a| a.get_info().device_type != wgpu::DeviceType::Cpu && a.limits().max_storage_buffers_per_shader_stage >= 9)
        .max_by_key(rank)
}

/// What a dispatch is to do (trace.wgsl's `Job`).
#[derive(Clone, Copy)]
struct Job {
    start: u32,
    count: u32,
    round: u32,
    a: f32,
    b: f32,
}

impl Job {
    fn bytes(self) -> [u8; 32] {
        let mut b = [0u8; 32];
        for (i, w) in [self.start, self.count, self.round, 0, self.a.to_bits(), self.b.to_bits(), 0, 0].iter().enumerate() {
            b[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        b
    }
}

/// The card set up to trace the room: its device, the shader's two entry points, and what they read and write.
struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    room: wgpu::ComputePipeline,
    photo: wgpu::ComputePipeline,
    probe: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
    job: wgpu::Buffer,
    cube: wgpu::Buffer,
    photo_light: wgpu::Buffer,
    cast: wgpu::Buffer,
    cast_back: wgpu::Buffer,
    cube_back: wgpu::Buffer,
    photo_back: wgpu::Buffer,
    /// Rays the card's counted so far (it counts in 32 bits, round and round).
    cast_was: u32,
    /// The acceleration structure and what it's built of, kept as long as the card traces through them.
    _kept: Vec<Box<dyn std::any::Any>>,
}

const TEXELS: u32 = room::TEXELS as u32;
const PIXELS: u32 = room::PHOTO_PIXELS as u32;

fn storage(device: &wgpu::Device, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents, usage })
}

fn floats<const N: usize>(v: &[[f32; N]]) -> Vec<u8> {
    v.iter().flatten().flat_map(|f| f.to_le_bytes()).collect()
}

impl Card {
    fn new(adapter: &wgpu::Adapter, query: bool, scene: &room::gpu::ForGpu) -> Result<Card, String> {
        let mut limits = wgpu::Limits { max_storage_buffers_per_shader_stage: 9, max_storage_buffer_binding_size: adapter.limits().max_storage_buffer_binding_size, ..wgpu::Limits::default() };
        if query {
            limits = limits.using_minimum_supported_acceleration_structure_values();
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("NOVIDEO"),
            required_features: if query { wgpu::Features::EXPERIMENTAL_RAY_QUERY } else { wgpu::Features::empty() },
            required_limits: limits,
            // Ray queries are, as wgpu has them: what may go wrong in them is the card's to sort out, and the daemon's to trace
            // on the processor instead.
            experimental_features: if query { unsafe { wgpu::ExperimentalFeatures::enabled() } } else { wgpu::ExperimentalFeatures::disabled() },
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
        let rw = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
        let read = wgpu::BufferUsages::STORAGE;
        let back = |size: u64| device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let job = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 32, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let cube = storage(&device, &vec![0u8; TEXELS as usize * 16], rw);
        let photo_light = storage(&device, &vec![0u8; PIXELS as usize * 16], rw);
        let cast = storage(&device, &[0u8; 4], rw);
        let lena = storage(&device, &floats(&scene.lena), read);
        let glows = storage(&device, &floats(&scene.glows), read);
        let dealt = storage(&device, &scene.dealt.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>(), read);
        let caustics = storage(&device, &scene.caustics.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>(), read);
        let tris = storage(&device, &floats(&scene.tris), read);
        let mut kept: Vec<Box<dyn std::any::Any>> = Vec::new();
        let entry = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
        let buffer = |read_only: bool| wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None };
        let mut entries = vec![entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })];
        entries.extend([(1, false), (2, false), (3, false), (4, true), (5, true), (6, true), (7, true), (8, true)].map(|(b, r)| entry(b, buffer(r))));
        let pot = if query {
            entries.push(entry(9, wgpu::BindingType::AccelerationStructure { vertex_return: false }));
            // Three structures (pot_query.wgsl): the teapot alone; the room's other solid things; the front wall's picture light.
            // Each by its mask, knowing where its triangles start in the shader's `TRIS`.
            const MASKS: [u8; 3] = [4, 1, 2];
            const NAMES: [&str; 3] = ["the teapot", "the room's solid things", "the front wall's picture light"];
            let lots: Vec<(wgpu::Buffer, wgpu::BlasTriangleGeometrySizeDescriptor, wgpu::Blas)> = scene
                .corners
                .iter()
                .zip(NAMES)
                .map(|(corners, name)| {
                    let buffer = storage(&device, &floats(corners), wgpu::BufferUsages::BLAS_INPUT);
                    let size = wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: corners.len() as u32, index_format: None, index_count: None, flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE };
                    let blas = device.create_blas(&wgpu::CreateBlasDescriptor { label: Some(name), flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build }, wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] });
                    (buffer, size, blas)
                })
                .collect();
            let mut tlas = device.create_tlas(&wgpu::CreateTlasDescriptor { label: Some("the room"), max_instances: 3, flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build });
            const UNTURNED: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
            for (i, (_, _, blas)) in lots.iter().enumerate() {
                tlas[i] = Some(wgpu::TlasInstance::new(blas, UNTURNED, scene.firsts[i], MASKS[i], 0, wgpu::AccelerationStructureInstanceFlags::empty()));
            }
            let mut enc = device.create_command_encoder(&Default::default());
            let entries: Vec<wgpu::BlasBuildEntry> = lots
                .iter()
                .map(|(buffer, size, blas)| wgpu::BlasBuildEntry { blas, geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry { size, vertex_buffer: buffer, first_vertex: 0, vertex_stride: 12, index_buffer: None, first_index: None, transform_buffer: None, transform_buffer_offset: None }]) })
                .collect();
            enc.build_acceleration_structures(entries.iter(), std::iter::once(&tlas));
            queue.submit([enc.finish()]);
            for (buffer, _, blas) in lots {
                kept.push(Box::new(buffer));
                kept.push(Box::new(blas));
            }
            Pot::Query(tlas)
        } else {
            entries.push(entry(9, buffer(true)));
            Pot::Tree(storage(&device, &scene.nodes.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>(), read))
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
        let source = room::gpu::source(query, &scene.constants);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("trace.wgsl"), source: wgpu::ShaderSource::Wgsl(source.into()) });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = |entry: &str| device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(entry), layout: Some(&pipeline_layout), module: &module, entry_point: Some(entry), compilation_options: Default::default(), cache: None });
        let (room, photo, probe) = (pipeline("room"), pipeline("photo"), pipeline("probe"));
        let pot_binding = match &pot {
            Pot::Query(tlas) => tlas.as_binding(),
            Pot::Tree(nodes) => nodes.as_entire_binding(),
        };
        let resources = [&job, &cube, &photo_light, &cast, &lena, &glows, &dealt, &caustics, &tris].map(wgpu::Buffer::as_entire_binding).into_iter().chain([pot_binding]);
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &resources.enumerate().map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect::<Vec<_>>() });
        kept.push(Box::new(pot));
        kept.extend([lena, glows, dealt, caustics, tris].map(|b| Box::new(b) as Box<dyn std::any::Any>));
        let (cast_back, cube_back, photo_back) = (back(4), back(TEXELS as u64 * 16), back(PIXELS as u64 * 16));
        Ok(Card { device, queue, room, photo, probe, bind, job, cube, photo_light, cast, cast_back, cube_back, photo_back, cast_was: 0, _kept: kept })
    }

    /// One dispatch, waited for: the rays it cast.
    fn run(&mut self, pipeline: &wgpu::ComputePipeline, job: Job, a_group: u32) -> Result<u64, String> {
        self.queue.write_buffer(&self.job, 0, &job.bytes());
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.dispatch_workgroups(job.count.div_ceil(a_group), 1, 1);
        }
        enc.copy_buffer_to_buffer(&self.cast, 0, &self.cast_back, 0, 4);
        self.queue.submit([enc.finish()]);
        let got = self.read(&self.cast_back)?;
        let now = u32::from_le_bytes([got[0], got[1], got[2], got[3]]);
        let rays = now.wrapping_sub(self.cast_was);
        self.cast_was = now;
        Ok(u64::from(rays))
    }

    /// What's in `back`, once the card's done what it's been given.
    fn read(&self, back: &wgpu::Buffer) -> Result<Vec<u8>, String> {
        back.map_async(wgpu::MapMode::Read, .., |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("the graphics card: {e}"))?;
        let got = back.get_mapped_range(..).map_err(|e| format!("the graphics card: {e}"))?.to_vec();
        back.unmap();
        Ok(got)
    }

    /// The cube map's sums and the photograph's, as they stand: four numbers a texel (its light's sums, and how many looks), and
    /// four a pixel (its light's sums, and nothing).
    fn sums(&self) -> Result<(Vec<f32>, Vec<f32>), String> {
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&self.cube, 0, &self.cube_back, 0, TEXELS as u64 * 16);
        enc.copy_buffer_to_buffer(&self.photo_light, 0, &self.photo_back, 0, PIXELS as u64 * 16);
        self.queue.submit([enc.finish()]);
        let as_floats = |b: Vec<u8>| b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        Ok((as_floats(self.read(&self.cube_back)?), as_floats(self.read(&self.photo_back)?)))
    }
}

/// The teapot as the shader meets it: through the card's acceleration structure, or its tree.
enum Pot {
    Query(wgpu::Tlas),
    Tree(wgpu::Buffer),
}

/// How many of a dispatch's next: as many as take about `DISPATCH`, by how long `count` took, in whole groups of 64.
fn next_count(count: u32, took: Duration) -> u32 {
    let k = DISPATCH.as_secs_f64() / took.as_secs_f64().max(1e-4);
    let next = (f64::from(count) * k.clamp(0.5, 2.0)) as u32;
    (next / 64 * 64).clamp(LEAST, TEXELS)
}

/// The room traced on the card: its caustics on the processor first; its ray tracing cores proved, if it has ray queries
/// (`probe`); then rounds of looks at every texel and paths through every pixel, as `pms_livinginabox::render` takes them. How
/// many: watched on an NVIDIA card (`nvidia`), the processor races it (`race`, its threads where `plan` says) and it takes its
/// rounds and no more; watched on another maker's, its rounds or `WATCHED_FOR`, whichever's first, but at least the processor's;
/// not watched, its rounds, leaving the card to whatever else wants it half the time. The window's shown the views as they
/// stand on a thread of their own, so that the card never waits on it.
#[allow(clippy::too_many_arguments)]
fn trace(adapter: &wgpu::Adapter, query: bool, shown: &[u8], watched: bool, nvidia: bool, race: Option<&Race>, plan: Option<&cpu::Plan>, progress: &Progress) -> Result<room::Traced, String> {
    if let Some(p) = plan {
        cpu::pin(&p.card);
        cpu::ahead();
    }
    let scene = room::gpu::scene(shown, progress)?;
    let mut card = if query { proved(adapter, &scene)? } else { Card::new(adapter, false, &scene)? };
    let (to_show, shows) = std::sync::mpsc::sync_channel::<(Vec<f32>, Vec<f32>, usize)>(1);
    let began = Instant::now();
    let more = |round: usize| match (watched, race.is_some() || nvidia) {
        (true, false) => round < room::ROUNDS || (round < room::gpu::ROUNDS && began.elapsed() < room::WATCHED_FOR),
        _ => round < room::gpu::ROUNDS,
    };
    let (sums, photo, round) = std::thread::scope(|scope| -> Result<_, String> {
        scope.spawn(move || {
            if let Some(p) = plan {
                cpu::pin(&p.card);
            }
            for (cube, photo, rounds) in shows {
                show(&cube, &photo, rounds);
            }
        });
        if let Some(race) = race {
            let _ = race.began.set(Instant::now());
            let racers = plan.map(|p| &p.racers[..]);
            scope.spawn(move || {
                scene.race(race.threads, &race.progress, &|k| {
                    if let Some(at) = racers.and_then(|r| r.get(k)) {
                        cpu::pin(at);
                    }
                })
            });
        }
        let traced = rounds(&mut card, progress, watched, more, &to_show);
        if let Some(race) = race {
            race.end();
        }
        drop(to_show);
        traced
    })?;
    show(&sums, &photo, round);
    let paths = round * room::PHOTO_PATHS_A_ROUND;
    let weight = sums.as_chunks::<4>().0.iter().map(|t| t[3]).collect();
    let sums = sums.as_chunks::<4>().0.iter().flat_map(|t| [t[0], t[1], t[2]]).collect();
    let cube = room::cube::Cube::of_sums(room::SIZE_ACROSS, 3, sums, weight).ok_or("the cube map came back the wrong size")?;
    let photo: Vec<f32> = photo.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]].map(|s| room::toned(f64::from(s), paths))).collect();
    Ok(room::finished(cube, &photo, shown.to_vec()))
}

/// The card set up to trace with its ray tracing cores, if they prove themselves (`probe`), and with its tree walked in compute
/// if not: the same rays at the teapot through each, timed, and met as often (or something's wrong with one), the cores much the
/// quicker. Says which, and how it went (`cores`).
fn proved(adapter: &wgpu::Adapter, scene: &room::gpu::ForGpu) -> Result<Card, String> {
    let mut tree = Card::new(adapter, false, scene)?;
    let ((tree_took, tree_met), (tree_room, _)) = (probe(&mut tree, false)?, probe(&mut tree, true)?);
    let mut cores = Card::new(adapter, true, scene)?;
    let ((cores_took, cores_met), (cores_room, _)) = (probe(&mut cores, false)?, probe(&mut cores, true)?);
    let agree = cores_met.abs_diff(tree_met) * 100 <= tree_met.max(1);
    let used = agree && tree_took.as_secs_f64() >= cores_took.as_secs_f64() * PROVEN && tree_room > cores_room;
    say(&format!("cores {} {} {} {PROBE_RAYS} {cores_met} {tree_met} {} {}", if used { "yes" } else { "no" }, cores_took.as_micros(), tree_took.as_micros(), cores_room.as_micros(), tree_room.as_micros()));
    Ok(if used { cores } else { tree })
}

/// `PROBE_RAYS` rays (trace.wgsl's `probe`): at the teapot alone, or through the whole `room`. The quickest of three goes
/// (after one to wake the card up), and how many met something.
fn probe(card: &mut Card, room: bool) -> Result<(Duration, u64), String> {
    let pipeline = card.probe.clone();
    let job = |round| Job { start: 0, count: PROBE_RAYS, round, a: if room { 1.0 } else { 0.0 }, b: 0.0 };
    card.run(&pipeline, job(1), 64)?;
    let mut best = Duration::MAX;
    let mut met = 0;
    for _ in 0..3 {
        let began = Instant::now();
        met = card.run(&pipeline, job(1), 64)?;
        best = best.min(began.elapsed());
    }
    Ok((best, met))
}

/// The card's rounds, while `more` says (given how many are done): each a look more at every texel and paths through every pixel,
/// in dispatches of about `DISPATCH`. The views as they stand go to `to_show` every so often, if it's not still showing the
/// last. What's summed, the cube map's and the photograph's, and how many rounds.
fn rounds(card: &mut Card, progress: &Progress, watched: bool, more: impl Fn(usize) -> bool, to_show: &std::sync::mpsc::SyncSender<(Vec<f32>, Vec<f32>, usize)>) -> Result<(Vec<f32>, Vec<f32>, usize), String> {
    let mut counts = [LEAST; 2];
    let mut shown_at: Option<Instant> = None;
    let mut round = 0usize;
    while more(round) {
        let (a, b) = room::look_at(round);
        for (which, all, a_group) in [(0, TEXELS, TEXELS_A_GROUP), (1, PIXELS, PIXELS_A_GROUP)] {
            let mut start = 0;
            while start < all {
                let count = counts[which].min(all - start);
                let pipeline = if which == 0 { card.room.clone() } else { card.photo.clone() };
                let began = Instant::now();
                let rays = card.run(&pipeline, Job { start, count, round: round as u32, a: a as f32, b: b as f32 }, a_group)?;
                let took = began.elapsed();
                progress.rays.fetch_add(rays, Ordering::Relaxed);
                if which == 0 {
                    progress.texels.fetch_add(u64::from(count), Ordering::Relaxed);
                } else {
                    progress.pixels.fetch_add(u64::from(count), Ordering::Relaxed);
                }
                if count == counts[which] {
                    counts[which] = next_count(count, took);
                }
                if !watched {
                    std::thread::sleep(took);
                }
                start += count;
            }
        }
        round += 1;
        if shown_at.is_none_or(|at| at.elapsed() >= SHOW_EVERY) {
            let (cube, photo) = card.sums()?;
            // Still showing the last: this one's skipped.
            let _ = to_show.try_send((cube, photo, round));
            shown_at = Some(Instant::now());
        }
    }
    let (cube, photo) = card.sums()?;
    Ok((cube, photo, round))
}

/// The room and the photograph as they stand, for NOVIDEO's window, row by row (pms-novideo's `row` lines).
fn show(cube: &[f32], photo: &[f32], rounds: usize) {
    let hex: Vec<[u8; 2]> = (0..=255u8).map(|b| { let s = format!("{b:02x}"); [s.as_bytes()[0], s.as_bytes()[1]] }).collect();
    let code = |l: f32| room::cube::code(l).round() as u8;
    let size = room::SIZE_ACROSS;
    let mut out = std::io::stdout().lock();
    let mut line = String::new();
    for face in 0..6 {
        for y in 0..size {
            line.clear();
            let _ = write!(line, "row {face} {y} ");
            for x in 0..size {
                let t = &cube[((face * size + y) * size + x) * 4..][..4];
                for c in 0..3 {
                    let b = if t[3] > 0.0 { code(t[c] / t[3]) } else { 0 };
                    line.push(hex[b as usize][0] as char);
                    line.push(hex[b as usize][1] as char);
                }
            }
            line.push('\n');
            if out.write_all(line.as_bytes()).is_err() {
                std::process::exit(1);
            }
        }
    }
    let paths = rounds * room::PHOTO_PATHS_A_ROUND;
    for y in 0..room::PHOTO_H {
        line.clear();
        let _ = write!(line, "row 6 {y} ");
        for x in 0..room::PHOTO_W {
            let p = &photo[(y * room::PHOTO_W + x) * 4..][..3];
            for s in p {
                let b = code(room::toned(f64::from(*s), paths));
                line.push(hex[b as usize][0] as char);
                line.push(hex[b as usize][1] as char);
            }
        }
        line.push('\n');
        if out.write_all(line.as_bytes()).is_err() {
            std::process::exit(1);
        }
    }
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shader as the card's given it, both kinds, read and checked as wgpu checks it before any card sees it.
    #[test]
    fn the_shader_reads_and_checks_both_ways() {
        let shown: Vec<u8> = (0..room::LENA_PIXELS * room::LENA_PIXELS * 3).map(|i| (i % 256) as u8).collect();
        let scene = room::gpu::scene(&shown, &Progress::default()).unwrap();
        for query in [true, false] {
            let source = room::gpu::source(query, &scene.constants);
            let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            let mut checker = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
            if let Err(e) = checker.validate(&module) {
                panic!("{}", e.emit_to_string(&source));
            }
            for entry in ["room", "photo"] {
                assert!(module.entry_points.iter().any(|e| e.name == entry), "{entry}");
            }
        }
    }
}
