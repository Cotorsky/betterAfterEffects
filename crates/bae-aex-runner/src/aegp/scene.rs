//! What plug-ins ask about layers while no frame is drawn: in idle time, for a command of
//! theirs in the menus, and once they changed the project while the user works with them. BAE
//! says all of the layer's comp as it is then ([`bae_aex_host::ipc::Scene`]), and it is read
//! like a frame's. It is read again when the project is another one.
//!
//! A property a plug-in holds is known by where it is in the layer ([`Node`]), since the tree
//! is another one after a change.

use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard, PoisonError};

use bae_aex_host::ipc::{MaskPath, Scene, StreamGroup};

use super::{draws, idle, script};
use crate::host::tree::TreeEntry;
use crate::host::{FrameCall, running};

thread_local! {
    /// The comps asked about, with the project's stamp then.
    static COMPS: RefCell<Vec<(u64, Box<FrameCall>)>> = const { RefCell::new(Vec::new()) };
}

/// The comp `of` (an ExtendScript expression) gives, at comp second `at` or where its time is.
fn read(of: &str, at: Option<f64>) -> Option<Scene> {
    let at = at.map_or(String::new(), |t| t.to_string());
    let text = idle::run(&format!(
        "(function () {{ var c = {of}; return c ? c.__scene({at}) : ''; }})()"
    ));
    let text = text.ok().filter(|t| !t.is_empty())?;
    match bae_model::read_json(text.as_bytes()) {
        Ok(scene) => Some(scene),
        Err(e) => {
            eprintln!("bae-aex-runner: BAE described a comp in a way that is not known: {e}");
            None
        }
    }
}

/// Comp `comp` at comp second `t`.
pub(crate) fn scene_at(comp: u32, t: f64) -> Option<Scene> {
    read(&idle::comp_expr(comp), Some(t))
}

/// The comp layer `layer` is in, as it is now.
pub(super) fn comp_of<'a>(layer: u32) -> Option<&'a mut FrameCall> {
    let now = script::idle_stamp()?.now;
    let known = |all: &mut Vec<(u64, Box<FrameCall>)>| {
        let found = all.iter_mut().find(|(at, f)| *at == now && f.has(layer));
        found.map(|(_, f)| &raw mut **f)
    };
    let found = COMPS.with_borrow_mut(known).or_else(|| {
        let of = format!(
            "(function (l) {{ return l ? l.containingComp : null; }})(app.project.layerByID({layer}))"
        );
        let comp = Box::new(FrameCall::of_scene(read(&of, None)?));
        COMPS.with_borrow_mut(|all| {
            // (Who is still at one of before goes on with it: the last two stay.)
            let old = all.iter().filter(|(at, _)| *at != now).count();
            let mut gone = old.saturating_sub(2);
            all.retain(|(at, _)| {
                let goes = gone > 0 && *at != now;
                gone -= usize::from(goes);
                !goes
            });
            all.push((now, comp));
            known(all)
        })
    })?;
    // SAFETY: boxes stay where they are, and as long as the caller, which asks for no other
    // project twice meanwhile.
    Some(unsafe { &mut *found })
}

/// The frame layer `layer` is told of in: the one that is open as long as it is as in the
/// project, else the layer's comp as it is now.
///
/// # Safety
/// Called while the plug-in runs a command or an idle hook, with no other reference to the
/// frame.
pub(super) unsafe fn frame_of<'a>(layer: u32) -> Option<&'a mut FrameCall> {
    // SAFETY: as the caller accepts.
    let open = unsafe { running() }.and_then(|c| c.frame.as_mut());
    match open {
        Some(frame) if draws() || !script::moved_on() && frame.slot(layer).is_some() => Some(frame),
        open => comp_of(layer).or(open),
    }
}

/// A property of a layer: the groups it is in and itself, each with its place in the one before.
#[derive(Clone, PartialEq)]
struct Node {
    layer: u32,
    path: Vec<(String, u32)>,
}

static NODES: Mutex<Vec<Node>> = Mutex::new(Vec::new());

fn nodes() -> MutexGuard<'static, Vec<Node>> {
    NODES.lock().unwrap_or_else(PoisonError::into_inner)
}

fn path_of(tree: &[TreeEntry], index: u32) -> Option<Vec<(String, u32)>> {
    let mut path = Vec::new();
    let mut at = index;
    while let Some(parent) = tree.get(at as usize)?.parent {
        let place = (tree.get(parent as usize)?.children.iter()).position(|c| *c == at)?;
        path.push((tree[at as usize].match_name.to_string(), place as u32));
        at = parent;
    }
    path.reverse();
    Some(path)
}

/// A number for property `index` of `layer`'s tree that stays its number: to be asked for
/// again with [`found`]. None while a frame is drawn, which has one tree.
pub(super) fn node(layer: u32, index: u32) -> Option<u32> {
    if draws() {
        return None;
    }
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let path = path_of(unsafe { frame_of(layer) }?.slot(layer)?.entries(), index)?;
    let node = Node { layer, path };
    let mut all = nodes();
    let at = all.iter().position(|n| *n == node).unwrap_or_else(|| {
        all.push(node);
        all.len() - 1
    });
    Some(at as u32)
}

/// The layer of property `node`, and its place in the layer's tree as it is now.
pub(super) fn found(node: u32) -> Option<(u32, u32)> {
    let Node { layer, path } = nodes().get(node as usize)?.clone();
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let tree = unsafe { frame_of(layer) }?.slot(layer)?.entries();
    let mut at = 0;
    for (name, place) in &path {
        let group = tree.get(at as usize)?;
        let same = |c: &&u32| tree[**c as usize].match_name == *name.as_str();
        let there = group.children.get(*place as usize).filter(same);
        // (Of one name there is one, but in groups that count.)
        let other = || match group.group {
            StreamGroup::Indexed => None,
            _ => group.children.iter().find(same),
        };
        at = *there.or_else(other)?;
    }
    Some((layer, at))
}

/// The layer of property `node`, and its place in the group it is in.
pub(super) fn place(node: u32) -> Option<(u32, usize)> {
    let all = nodes();
    let node = all.get(node as usize)?;
    let place = node.path.last()?.1;
    (place != u32::MAX).then_some((node.layer, place as usize))
}

/// The members of the group `node` is in are at other places now: `to` says where the one at
/// a place is, none if it is gone. (What a plug-in holds goes with them.)
fn moved(node: u32, to: impl Fn(u32) -> Option<u32>) {
    let mut all = nodes();
    let Some(Node { layer, path }) = all.get(node as usize).cloned() else {
        return;
    };
    let Some((_, around)) = path.split_last() else {
        return;
    };
    for n in all.iter_mut() {
        if n.layer == layer && n.path.len() > around.len() && n.path.starts_with(around) {
            // (A place nothing is at.)
            let place = &mut n.path[around.len()].1;
            if *place != u32::MAX {
                *place = to(*place).unwrap_or(u32::MAX);
            }
        }
    }
}

/// The member at place `at` of the group `node` is in is gone.
pub(super) fn taken(node: u32, at: u32) {
    moved(node, |place| match place.cmp(&at) {
        std::cmp::Ordering::Less => Some(place),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(place - 1),
    });
}

/// There is another member in the group `node` is in, at place `at`.
pub(super) fn put_in(node: u32, at: u32) {
    moved(node, |place| Some(place + u32::from(place >= at)));
}

/// The member of the group at place `from` is at place `to` of it now.
pub(super) fn carried(node: u32, from: u32, to: u32) {
    moved(node, |place| {
        Some(match place {
            p if p == from => to,
            p if from < p && p <= to => p - 1,
            p if to <= p && p < from => p + 1,
            p => p,
        })
    });
}

/// The ExtendScript expression for property `index` of `layer`'s tree, with `l` the layer.
pub(super) fn expression(layer: u32, index: u32) -> Option<String> {
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let tree = unsafe { frame_of(layer) }?.slot(layer)?.entries();
    let path = path_of(tree, index)?;
    let mut out = String::from("l");
    let mut group = tree.first()?;
    let mut around: &str = "";
    for (name, place) in &path {
        // Members of a group that counts are told by their place; so are an effect's own
        // parameters, the first of which is the layer it is on.
        let counts = group.group == StreamGroup::Indexed;
        let number = name.rsplit_once('-').map_or("", |(_, number)| number);
        let parameter = around == "ADBE Effect Parade"
            && number.len() == 4
            && number.bytes().all(|b| b.is_ascii_digit());
        out += &match (counts, parameter) {
            (true, _) => format!(".property({})", place + 1),
            (_, true) => format!(".property({place})"),
            _ => format!(".property({})", idle::quoted(name)),
        };
        around = &group.match_name;
        group = &tree[*group.children.get(*place as usize)? as usize];
    }
    Some(out)
}

/// The path `m` as a script's Shape.
pub(super) fn shape(m: &MaskPath) -> String {
    let points = |of: [usize; 2]| {
        let all = m.vertices.iter().map(|v| format!("[{}, {}]", v[of[0]], v[of[1]]));
        all.collect::<Vec<_>>().join(", ")
    };
    let feathers = |of: usize| {
        let all = m.feathers.iter().map(|f| f[of].to_string());
        all.collect::<Vec<_>>().join(", ")
    };
    let feathered = match m.feathers.is_empty() {
        true => String::new(),
        false => format!(
            "s.featherSegLocs = [{}]; s.featherRelSegLocs = [{}]; s.featherRadii = [{}]; \
             s.featherRelCornerAngles = [{}]; s.featherTensions = [{}]; s.featherInterps = [{}]; \
             s.featherTypes = [{}]; ",
            feathers(0),
            feathers(1),
            feathers(2),
            feathers(3),
            feathers(4),
            feathers(5),
            feathers(6)
        ),
    };
    format!(
        "(function () {{ var s = new Shape(); s.vertices = [{}]; s.inTangents = [{}]; s.outTangents = [{}]; \
         s.closed = {}; {feathered}return s; }})()",
        points([0, 1]),
        points([2, 3]),
        points([4, 5]),
        m.closed
    )
}
