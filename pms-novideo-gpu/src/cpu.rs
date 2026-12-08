//! Where the tracer's threads run while the processor races the card: the thread that feeds the card on a core of its own, of
//! the fastest kind there is (a hybrid's performance cores), and the processor's racers one to each logical processor of every
//! other core, performance and efficiency both. Neither gets in the other's way, and no racer shares the card's core (its other
//! half, with SMT).

use windows::Win32::System::SystemInformation::{GROUP_AFFINITY, GetLogicalProcessorInformationEx, RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadGroupAffinity, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};

/// Where they go: the card's thread's core (all its logical processors), and a logical processor for each racer.
pub struct Plan {
    pub card: GROUP_AFFINITY,
    pub racers: Vec<GROUP_AFFINITY>,
}

/// The processor's cores as Windows has them: each its group, its logical processors (a mask), and its efficiency class (the
/// higher, the faster the kind).
fn cores() -> Vec<(u16, usize, u8)> {
    let mut len = 0u32;
    let _ = unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut len) };
    if len == 0 {
        return Vec::new();
    }
    // As the records are laid out: eight-byte aligned.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    let at = buf.as_mut_ptr().cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
    if unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, Some(at), &mut len) }.is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut offset = 0usize;
    // Each record's as long as it says (a core's is shorter than the type, which has room for every kind): its kind and its
    // length come first.
    while offset + 8 <= len as usize {
        let rec = unsafe { &*buf.as_ptr().cast::<u8>().add(offset).cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>() };
        if rec.Size == 0 || offset + rec.Size as usize > len as usize {
            break;
        }
        if rec.Relationship == RelationProcessorCore {
            let p = unsafe { &rec.Anonymous.Processor };
            // A core's in one group: its first mask is all of it.
            let mask = p.GroupMask[0];
            out.push((mask.Group, mask.Mask, p.EfficiencyClass));
        }
        offset += rec.Size as usize;
    }
    out
}

/// The plan, if there are two cores or more to share out.
pub fn plan() -> Option<Plan> {
    let cores = cores();
    if cores.len() < 2 {
        return None;
    }
    let fastest = cores.iter().map(|c| c.2).max()?;
    // The last of the fastest: the first core takes more of Windows' own interrupts.
    let card = cores.iter().rposition(|c| c.2 == fastest)?;
    let racers: Vec<GROUP_AFFINITY> = cores
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != card)
        .flat_map(|(_, &(group, mask, _))| (0..usize::BITS).filter(move |b| (mask >> b) & 1 == 1).map(move |b| GROUP_AFFINITY { Mask: 1 << b, Group: group, ..Default::default() }))
        .collect();
    (!racers.is_empty()).then(|| Plan { card: GROUP_AFFINITY { Mask: cores[card].1, Group: cores[card].0, ..Default::default() }, racers })
}

/// The calling thread kept to `to`.
pub fn pin(to: &GROUP_AFFINITY) {
    let _ = unsafe { SetThreadGroupAffinity(GetCurrentThread(), to, None) };
}

/// The calling thread ahead of the racers, should Windows have to choose: the card's waiting on it.
pub fn ahead() {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
}
