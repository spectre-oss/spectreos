use super::*;

/// How a MotionLayout responds to child layout requests during a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionLayoutPolicy { HonorRequest, IgnoreRequest, CallMeasure }

#[derive(Clone)]
pub(super) struct MotionLayoutBoundsCache {
    bounds: Rect,
    parent: u64,
    edge: Option<usize>,
    temporary: bool,
    variants: (usize, usize),
    density: f32,
    font_scale: f32,
    metrics: TextMetrics,
    rtl: bool,
    measure_during_transition: bool,
    starts: Vec<Rect>,
    ends: Vec<Rect>,
}

/// Estimate an animated wrap-content extent from the two solved endpoint sets.
pub(super) fn motion_wrap_content_extent(node: &Node, parent: u64, bounds: Rect, state: &LayoutState,
    metrics: TextMetrics, horizontal: bool, wrap_width: bool, wrap_height: bool) -> Option<f32> {
    let scene = *state.motion_scenes.get(node.id)?;
    let (edges, active) = state.motion_transitions.get(node.id)?;
    let same_available = {
        let mut available = state.motion_wrap_available.borrow_mut();
        let constraints = (bounds.width, wrap_width, wrap_height);
        let entry = available.entry((node.id, horizontal)).or_insert((constraints, true));
        if entry.0 != constraints { *entry = (constraints, true); }
        !entry.1
    };
    let edge = edges[*active];
    let playback = state.motion_playback.get(node.id);
    let graph_progress = playback.map_or(0.0, |playback| state.motion_measure_frame.map_or(
        playback.retained_display_progress.filter(|_| playback.reported_target.is_some()).unwrap_or(playback.progress), |(now, reduced)| {
        state.predicted_motion_progress(node.id, *playback, now, reduced)
    }));
    let animation = state.motion_set_animations.get(node.id);
    let progress = animation.map_or(graph_progress, |animation| state.motion_measure_frame.map_or(animation.listener_progress, |(now, reduced)| {
        if reduced { 1.0 }
        else { animation.started.map_or(0.0, |started| ((now - started).max(0.0) / animation.duration).min(1.0) as f32) }
    }));
    let policy_edge = if animation.is_some() { None } else { Some(*active) };
    let policy = state.motion_layout_policies.get(&(node.id, policy_edge))
        .or_else(|| state.motion_layout_policies.get(&(node.id, None)))
        .copied().unwrap_or(MotionLayoutPolicy::IgnoreRequest);
    if same_available && policy != MotionLayoutPolicy::HonorRequest && progress > 0.0 && progress < 1.0
        && !state.motion_dynamic_starts.contains_key(node.id)
        && let Some(cache) = state.motion_layout_bounds_cache.get(node.id).filter(|cache|
            cache.temporary == animation.is_some() && !cache.measure_during_transition && cache.parent == parent && cache.edge == Some(*active)
                && cache.variants == playback.map_or((0, 0), |playback| playback.responsive_slots)
                && cache.density == state.density && cache.font_scale == state.font_scale
                && cache.metrics == metrics && cache.rtl == state.rtl)
    {
        return Some(if horizontal { cache.bounds.width.min(bounds.width) } else { cache.bounds.height });
    }
    let edits = state.motion_runtime_endpoints(node.id);
    let start = edits[0].as_deref().unwrap_or(state.motion_start_node(node.id)?.children);
    let end = edits[1].as_deref().unwrap_or(scene.end.children);
    let extent = |children: &[Node], biases, percents, ratios, sizes, extent_bounds: Rect, extent_horizontal: bool| {
        let positions = constraint_positions_for_children_with_overrides(children, parent, extent_bounds, state, metrics,
            wrap_width, wrap_height, Some(biases), Some(percents), Some(ratios), Some(sizes));
        let visibility = constraint_group_visibilities(children, state);
        let (_, claimed) = resolve_constraint_placeholders(children, state);
        positions.iter().enumerate().filter(|(index, _)| visibility[*index] != Visibility::Gone
            && !is_constraint_helper(&children[*index]) && claimed[*index].is_none())
            .map(|(index, rect)| {
                let margin = children[index].resolved_margin(state);
                if extent_horizontal && state.rtl { extent_bounds.x + extent_bounds.width - (rect.x - margin[0]) }
                else if extent_horizontal { rect.x + rect.width + margin[2] }
                else { rect.y + rect.height + margin[3] }
            }).fold(0.0_f32, f32::max)
    };
    if let Some(animation) = animation {
        let from = extent(&animation.old, &animation.old_biases, &animation.old_percents, &animation.old_ratios, &animation.old_size_bounds, bounds, horizontal);
        let to = extent(&animation.new, &animation.new_biases, &animation.new_percents, &animation.new_ratios, &animation.new_size_bounds, bounds, horizontal);
        // AndroidX applies the scene interpolator while a temporary
        // transition is running, even on its initial zero-progress frame.
        // At completion it snaps to the endpoint without interpolation.
        let eased = if progress < 1.0 { animation.easing.sample_interpolator(progress) } else { 1.0 };
        return Some(from + (to - from) * eased);
    }
    let from_biases = state.motion_set_bias_values(node.id, edge.start_state);
    let from_percents = state.motion_set_percent_values(node.id, edge.start_state);
    let from_ratios = state.motion_set_ratio_values(node.id, edge.start_state);
    let from_sizes = state.motion_set_size_values(node.id, edge.start_state);
    let to_biases = state.motion_set_bias_values(node.id, edge.end_state);
    let to_percents = state.motion_set_percent_values(node.id, edge.end_state);
    let to_ratios = state.motion_set_ratio_values(node.id, edge.end_state);
    let to_sizes = state.motion_set_size_values(node.id, edge.end_state);
    let from = if let Some(dynamic) = state.motion_dynamic_starts.get(node.id) {
        let captured = dynamic.poses.values().next()?;
        if horizontal { captured.parent.width } else { captured.parent.height }
    } else { extent(start, &from_biases, &from_percents, &from_ratios, &from_sizes, bounds, horizontal) };
    let to = extent(end, &to_biases, &to_percents, &to_ratios, &to_sizes, bounds, horizontal);
    let easing = state.motion_dynamic_starts.get(node.id).map_or(scene.easing, |dynamic| dynamic.easing);
    // Direct linear drags can be predicted before the nested scene handles
    // input. Its wrap dimension and swipe sensitivity depend on each other, so solve
    // the small fixed-point problem without advancing the actual gesture.
    let both_wrap = matches!(node.width, Size::Wrap) && matches!(node.height, Size::Wrap);
    let predict_width = horizontal && matches!(node.width, Size::Wrap) && (both_wrap || matches!(node.height, Size::Dp(_)));
    let predict_height = !horizontal && matches!(node.height, Size::Wrap) && (both_wrap || matches!(node.width, Size::Dp(_)));
    let relative_override = state.motion_relative_override(node.id);
    let fixed_nested_center = |target: &str| {
        fn parent_of<'a>(nodes: &'a [Node], target: &str) -> Option<&'a Node> {
            nodes.iter().find_map(|node| if node.children.iter().any(|child| child.id == target) {
                Some(node)
            } else { parent_of(node.children, target) })
        }
        if state.motion_independent_views.keys().any(|(owner, _)| *owner == node.id) { return None; }
        let parent = parent_of(start, target)?;
        let end_parent = parent_of(end, target)?;
        if !matches!(parent.kind, Kind::Frame | Kind::Linear | Kind::Relative | Kind::ConstraintLayout)
            || std::mem::discriminant(&parent.kind) != std::mem::discriminant(&end_parent.kind)
            || parent.id != end_parent.id || state.motion_scenes.contains_key(parent.id) { return None; }
        if from_sizes.keys().chain(to_sizes.keys()).any(|(id, _)| *id == parent.id) { return None; }
        if !matches!((parent.width, parent.height, end_parent.width, end_parent.height),
            (Size::Dp(a), Size::Dp(b), Size::Dp(c), Size::Dp(d)) if a == c && b == d) { return None; }
        state.motion_collision_bounds.get(&(node.id, target)).map(|(local, _, _)| *local)
    };
    let progress = if (predict_width || predict_height)
        && state.motion_set_animations.get(node.id).is_none() && state.motion_dynamic_starts.get(node.id).is_none()
        && state.motion_edge_enabled(node.id, edge) && state.motion_interaction_enabled(node.id) == Some(true)
        && let (Some(input), Some(playback), Some(swipe), Some(cache)) = (state.motion_measure_input, playback, scene.swipe,
            state.motion_layout_bounds_cache.get(node.id))
        && let (Some(drag), Some(pointer)) = (playback.drag, input.pointer)
        && !input.pressed && !input.released && !input.cancelled && !input.blurred && input.scroll == [0.0, 0.0]
        && drag.eligible && drag.nested_child.is_none()
        && (!swipe.direction.rotates() || (!state.rtl
            && swipe.rotation_center.or_else(|| relative_override.as_deref().unwrap_or(scene.relative_targets).iter()
                .find_map(|&(child, center)| (Some(child) == swipe.anchor).then_some(center)))
                .is_none_or(|center| if center == node.id { true }
                    else { start.iter().any(|child| child.id == center) || motion_descendant(start, center).is_none()
                        || fixed_nested_center(center).is_some() })))
        && cache.parent == parent && cache.edge == Some(*active) && cache.metrics == metrics
        && cache.density == state.density && cache.font_scale == state.font_scale && cache.rtl == state.rtl
        && cache.variants == playback.responsive_slots
        && (if both_wrap { true } else if predict_width {
            matches!(node.height, Size::Dp(height) if (cache.bounds.height + node.resolved_padding(state)[1] + node.resolved_padding(state)[3] - state.dp(height)).abs() < 0.01)
        } else {
            matches!(node.width, Size::Dp(width) if (cache.bounds.width + node.resolved_padding(state)[0] + node.resolved_padding(state)[2] - state.dp(width)).abs() < 0.01)
        })
    {
        let rtl = match node.layout_direction { 1 => false, 2 => true, _ => state.rtl };
        let (axis, sign) = swipe.direction.axis_and_sign(rtl);
        let delta = pointer[axis] - drag.point[axis];
        if !swipe.direction.rotates() && (delta == 0.0 || (!drag.claimed && delta.abs() <= state.dp(swipe.threshold))) { progress }
        else {
            let padding = node.resolved_padding(state);
            let rotation_center = swipe.rotation_center.or_else(|| relative_override.as_deref().unwrap_or(scene.relative_targets)
                .iter().find_map(|&(child, center)| (Some(child) == swipe.anchor).then_some(center)));
            let root_offset = rotation_center.filter(|&center| center == node.id)
                .and_then(|_| state.motion_collision_bounds.get(&(node.id, node.id)))
                .map_or([0.0, 0.0], |(local, _, _)| [local.x, local.y]);
            let nested_center = rotation_center.and_then(fixed_nested_center);
            let fixed_width = cache.bounds.width + padding[0] + padding[2];
            let fixed_height = cache.bounds.height + padding[1] + padding[3];
            let sample = |estimate: f32, use_cached_bounds: bool| {
                let position = if playback.progress_is_interpolated { estimate } else { easing.sample(estimate) };
                let (width, height) = if use_cached_bounds {
                    (fixed_width, fixed_height)
                } else if predict_width {
                    let width = ((from + (to - from) * position).min(bounds.width).max(0.0) + padding[0] + padding[2])
                        .max(state.dp(node.min_width)).max(state.dp(node.background_min_size[0]))
                        .min(bounds.width + padding[0] + padding[2]);
                    let height = if both_wrap {
                        let measure_bounds = Rect { width: (width - padding[0] - padding[2]).max(0.0), height: 1_000_000.0, ..bounds };
                        let a = extent(start, &from_biases, &from_percents, &from_ratios, &from_sizes, measure_bounds, false);
                        let b = extent(end, &to_biases, &to_percents, &to_ratios, &to_sizes, measure_bounds, false);
                        (a + (b - a) * position + padding[1] + padding[3]).max(state.dp(node.min_height)).max(state.dp(node.background_min_size[1]))
                    } else { fixed_height };
                    (width, height)
                } else {
                    let width = if both_wrap {
                        let a = extent(start, &from_biases, &from_percents, &from_ratios, &from_sizes, bounds, true);
                        let b = extent(end, &to_biases, &to_percents, &to_ratios, &to_sizes, bounds, true);
                        ((a + (b - a) * position).max(0.0) + padding[0] + padding[2])
                            .max(state.dp(node.min_width)).max(state.dp(node.background_min_size[0]))
                            .min(bounds.width + padding[0] + padding[2])
                    } else { fixed_width };
                    (width, ((from + (to - from) * position).max(0.0) + padding[1] + padding[3])
                        .max(state.dp(node.min_height)).max(state.dp(node.background_min_size[1])))
                };
                let rotates = swipe.direction.rotates();
                // Both the rotation center and the anchor sample the same endpoint
                // geometry. Solve it once per candidate size, even when both exist.
                let inner = Rect { width: (width - padding[0] - padding[2]).max(0.0),
                    height: (height - padding[1] - padding[3]).max(0.0), ..cache.bounds };
                let needs_geometry = swipe.anchor.is_some_and(|id| start.iter().any(|child| child.id == id))
                    || (rotates && rotation_center.is_some_and(|id| start.iter().any(|child| child.id == id)));
                let solved = needs_geometry.then(|| {
                    let solve = |children, biases, percents, ratios, sizes| constraint_positions_for_children_with_overrides(
                        children, parent, inner, state, metrics, false, false, Some(biases), Some(percents), Some(ratios), Some(sizes));
                    if inner == cache.bounds && !cache.measure_during_transition {
                        (cache.starts.clone(), cache.ends.clone())
                    } else {
                        (solve(start, &from_biases, &from_percents, &from_ratios, &from_sizes),
                         solve(end, &to_biases, &to_percents, &to_ratios, &to_sizes))
                    }
                });
                let angular_delta = if rotates {
                    let center = rotation_center.and_then(|target| {
                        let index = start.iter().position(|child| child.id == target)?;
                        let (starts, ends) = solved.as_ref()?;
                        let quantizers = state.motion_quantizer_override(node.id);
                        let arcs = state.motion_child_arc_override(node.id);
                        let relative = state.motion_relative_override(node.id);
                        let source = state.motion_inserted_edge_source_config.get(&(node.id, *active))
                            .or_else(|| state.motion_runtime_set_source_config.get(&(node.id, edge.start_state)))
                            .map(|config| config.position_tracks.as_ref());
                        let geometry = MotionGeometry { scene, quantizers: quantizers.as_deref().unwrap_or(scene.quantizers),
                            child_path_arcs: arcs.as_deref().unwrap_or(scene.child_path_arcs),
                            relative_targets: relative.as_deref().unwrap_or(scene.relative_targets),
                            position_tracks: scene.position_tracks, source_position_tracks: source, owner: node.id,
                            selected_keys: &state.motion_position_selected_keys, selected_fits: &state.motion_position_selected_fits,
                            children: start, end_children: end, start_sizes: &from_sizes, end_sizes: &to_sizes,
                            starts, ends, bounds: inner };
                        let eased = if playback.progress_is_interpolated { progress } else { scene.easing.sample(progress) };
                        let mut positions = vec![eased; start.len()];
                        if progress > 0.0 && progress < 1.0 {
                            stagger_progress(scene, state.motion_stagger_override(node.id).as_deref(), ends, &mut positions);
                        }
                        let rect = if matches!(progress, 0.0 | 1.0)
                            && !geometry.quantizers.iter().any(|entry| entry.target == target)
                            && !scene.position_tracks.iter().any(|track| track.target == target) {
                            if progress == 0.0 { starts[index] } else { ends[index] }
                        } else {
                            let t = geometry.child_progress(index, positions[index], true);
                            geometry.position(index, t, start.len())
                        };
                        Some([rect.x + rect.width * 0.5, rect.y + rect.height * 0.5])
                    }).or_else(|| nested_center.map(|rect| [cache.bounds.x - padding[0] + rect.x + rect.width * 0.5,
                        cache.bounds.y - padding[1] + rect.y + rect.height * 0.5]))
                        .unwrap_or([cache.bounds.x - padding[0] + root_offset[0] + width * 0.5,
                            cache.bounds.y - padding[1] + root_offset[1] + height * 0.5]);
                    pointer_angle(pointer, center).zip(pointer_angle(drag.point, center))
                        .map_or(0.0, |(end, start)| shortest_angle(end, start))
                } else { delta };
                let range = swipe.anchor.and_then(|anchor| {
                    let index = start.iter().position(|child| child.id == anchor)?;
                    let (starts, ends) = solved.as_ref()?;
                    let quantizers = state.motion_quantizer_override(node.id);
                    let arcs = state.motion_child_arc_override(node.id);
                    let relative = state.motion_relative_override(node.id);
                    let source = state.motion_inserted_edge_source_config.get(&(node.id, *active))
                        .or_else(|| state.motion_runtime_set_source_config.get(&(node.id, edge.start_state)))
                        .map(|config| config.position_tracks.as_ref());
                    let geometry = MotionGeometry { scene, quantizers: quantizers.as_deref().unwrap_or(scene.quantizers),
                        child_path_arcs: arcs.as_deref().unwrap_or(scene.child_path_arcs),
                        relative_targets: relative.as_deref().unwrap_or(scene.relative_targets),
                        position_tracks: scene.position_tracks, source_position_tracks: source, owner: node.id,
                        selected_keys: &state.motion_position_selected_keys, selected_fits: &state.motion_position_selected_fits,
                        children: start, end_children: end, start_sizes: &from_sizes, end_sizes: &to_sizes,
                        starts, ends, bounds: inner };
                    use MotionSwipeSide::*;
                    let side = match swipe.side {
                        Top => [0.5, 0.0], Left => [0.0, 0.5], Right => [1.0, 0.5], Bottom => [0.5, 1.0],
                        Middle => [0.5, 0.5], Start if !rtl => [0.0, 0.5], End if rtl => [0.0, 0.5],
                        Start | End => [1.0, 0.5],
                    };
                    let lo = (progress - 0.001).max(0.0);
                    let hi = (progress + 0.001).min(1.0);
                    if rotates && hi > lo {
                        let sample = |index: usize, p: f32| {
                            let target = start[index].id;
                            if matches!(p, 0.0 | 1.0)
                                && !geometry.quantizers.iter().any(|entry| entry.target == target)
                                && !scene.position_tracks.iter().any(|track| track.target == target) {
                                return if p == 0.0 { starts[index] } else { ends[index] };
                            }
                            let eased = if playback.progress_is_interpolated { p } else { scene.easing.sample(p) };
                            let mut positions = vec![eased; start.len()];
                            if p > 0.0 && p < 1.0 {
                                stagger_progress(scene, state.motion_stagger_override(node.id).as_deref(), ends, &mut positions);
                            }
                            let t = geometry.child_progress(index, positions[index], true);
                            geometry.position(index, t, start.len())
                        };
                        let angle = |p| {
                            let anchor = sample(index, p);
                            let center = rotation_center.and_then(|target| start.iter().position(|child| child.id == target))
                                .map(|center| { let rect = sample(center, p); [rect.x + rect.width * 0.5, rect.y + rect.height * 0.5] })
                                .or_else(|| nested_center.map(|rect| [cache.bounds.x - padding[0] + rect.x + rect.width * 0.5,
                                    cache.bounds.y - padding[1] + rect.y + rect.height * 0.5]))
                                .unwrap_or([cache.bounds.x - padding[0] + root_offset[0] + width * 0.5,
                                    cache.bounds.y - padding[1] + root_offset[1] + height * 0.5]);
                            pointer_angle([anchor.x + side[0] * anchor.width, anchor.y + side[1] * anchor.height], center)
                        };
                        let rate = shortest_angle(angle(hi)?, angle(lo)?).abs() / (hi - lo);
                        return (rate > 0.001).then_some(rate * sign);
                    }
                    let point = |p| {
                        let t = geometry.child_progress(index, p, false);
                        let rect = geometry.position(index, t, start.len());
                        if axis == 0 { rect.x + side[0] * rect.width } else { rect.y + side[1] * rect.height }
                    };
                    (hi > lo).then(|| (point(hi) - point(lo)) / (hi - lo))
                }).unwrap_or_else(|| if swipe.anchor.is_some_and(|anchor| !start.iter().any(|child| child.id == anchor)) {
                    if rotates { sign * 0.0 } else { 0.0 }
                } else if rotates { sign * std::f32::consts::TAU } else { sign * width.min(height) });
                let sensitivity = if rotates { swipe.drag_scale / range }
                    else if (range * swipe.drag_scale).abs() < 0.01 { 100.0 } else { range.recip() };
                let delta = if rotates && (!drag.claimed && angular_delta.abs() <= 0.01_f32.to_radians()) { 0.0 } else { angular_delta };
                let next = if delta == 0.0 { progress } else { match swipe.release {
                    MotionSwipeRelease::NeverToStart => (progress + delta * sensitivity).clamp(0.01, 1.0),
                    MotionSwipeRelease::NeverToEnd => (progress + delta * sensitivity).clamp(0.0, 0.99),
                    _ => (progress + delta * sensitivity).clamp(0.0, 1.0),
                }};
                (next, delta, sensitivity)
            };
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..28 {
                let estimate = (low + high) * 0.5;
                if sample(estimate, false).0 > estimate { low = estimate; } else { high = estimate; }
                if high - low <= 0.00001 { break; }
            }
            let estimate = (low + high) * 0.5;
            if swipe.direction.rotates() && (sample(estimate, false).0 - estimate).abs() > 0.001 {
                // There may be no fixed point if the resizing center crosses
                // the touch. Use the pre-gesture geometry for both phases.
                let (next, delta, sensitivity) = sample(progress.clamp(0.0, 1.0), true);
                if let Some((now, _)) = state.motion_measure_frame {
                    state.motion_measure_swipe_fallback.borrow_mut().insert(node.id,
                        (now, *active, progress, pointer, next, delta, sensitivity));
                }
                next
            } else { estimate }
        }
    } else { progress };
    let progress = if playback.is_some_and(|playback| playback.progress_is_interpolated) { progress }
        else { easing.sample(progress) };
    Some(from + (to - from) * progress)
}

type SharedMotionEvent = (&'static str, i32);
type SharedMotionWake = std::sync::Arc<dyn Fn() + Send + Sync>;
type SharedMotionCallback = dyn Fn(&'static str, i32, i32) + Send + Sync;
/// Keeps a shared-value listener registered until the handle is dropped.
pub struct MotionSharedValuesListener {
    _callback: std::sync::Arc<SharedMotionCallback>,
}
#[derive(Clone, Default)]
struct SharedMotionQueueState {
    events: Vec<SharedMotionEvent>,
    keys: HashMap<&'static str, std::collections::HashSet<&'static str>>,
}
struct SharedMotionQueue {
    state: std::sync::Mutex<SharedMotionQueueState>,
    wake: Option<SharedMotionWake>,
}

#[derive(Default)]
struct MotionSharedValuesInner {
    values: HashMap<&'static str, i32>,
    listeners: Vec<std::sync::Weak<SharedMotionQueue>>,
    callbacks: Vec<(&'static str, std::sync::Weak<SharedMotionCallback>)>,
}

/// A shareable registry for integer MotionLayout shared values.
/// Layout states attached to the same registry receive changes in order.
#[derive(Clone, Default)]
pub struct MotionSharedValues(std::sync::Arc<std::sync::Mutex<MotionSharedValuesInner>>);

impl MotionSharedValues {
    /// Return the process-wide registry, shared by every caller.
    pub fn global() -> Self {
        static VALUES: std::sync::OnceLock<MotionSharedValues> = std::sync::OnceLock::new();
        VALUES.get_or_init(Self::default).clone()
    }

    /// Publish a changed value. Returns false for a duplicate or an unset -1.
    pub fn set(&self, key: &'static str, value: i32) -> bool {
        let mut inner = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let previous = inner.values.get(key).copied().unwrap_or(-1);
        if previous == value { return false; }
        inner.values.insert(key, value);
        let mut wakes = Vec::new();
        inner.listeners.retain(|listener| {
            let Some(queue) = listener.upgrade() else { return false };
            let mut state = queue.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.keys.values().any(|keys| keys.contains(key)) {
                state.events.push((key, value));
                if let Some(wake) = &queue.wake { wakes.push(wake.clone()); }
            }
            true
        });
        let mut callbacks = Vec::new();
        inner.callbacks.retain(|(listen_key, listener)| {
            let Some(callback) = listener.upgrade() else { return false };
            if *listen_key == key { callbacks.push(callback); }
            true
        });
        drop(inner);
        for callback in callbacks { callback(key, value, previous); }
        for wake in wakes { wake(); }
        true
    }

    pub fn get(&self, key: &str) -> Option<i32> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).values.get(key).copied()
    }

    /// Return the current value, or AndroidX's UNSET value (-1).
    pub fn get_value(&self, key: &str) -> i32 { self.get(key).unwrap_or(-1) }

    /// Listen for changed values on a key. Callbacks run synchronously after
    /// the registry lock is released and receive (key, new value, previous value).
    pub fn add_listener(&self, key: &'static str,
        callback: impl Fn(&'static str, i32, i32) + Send + Sync + 'static) -> MotionSharedValuesListener {
        let callback: std::sync::Arc<SharedMotionCallback> = std::sync::Arc::new(callback);
        self.0.lock().unwrap_or_else(|e| e.into_inner()).callbacks.push((key, std::sync::Arc::downgrade(&callback)));
        MotionSharedValuesListener { _callback: callback }
    }

    /// Register an existing listener for another key.
    pub fn add_listener_for_key(&self, key: &'static str, listener: &MotionSharedValuesListener) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).callbacks.push((key, std::sync::Arc::downgrade(&listener._callback)));
    }

    /// Remove all registrations of this listener for one key.
    pub fn remove_listener(&self, key: &str, listener: &MotionSharedValuesListener) {
        let target = std::sync::Arc::downgrade(&listener._callback);
        self.0.lock().unwrap_or_else(|e| e.into_inner()).callbacks.retain(|(registered_key, callback)|
            *registered_key != key || !callback.ptr_eq(&target));
    }

    /// Remove this listener from every key.
    pub fn remove_listener_from_all(&self, listener: &MotionSharedValuesListener) {
        let target = std::sync::Arc::downgrade(&listener._callback);
        self.0.lock().unwrap_or_else(|e| e.into_inner()).callbacks.retain(|(_, callback)| !callback.ptr_eq(&target));
    }

    /// Remove all host and layout listeners without clearing stored values.
    /// Layout events queued before this call remain available for delivery.
    pub fn clear_listeners(&self) {
        let mut inner = self.0.lock().unwrap_or_else(|e| e.into_inner());
        inner.callbacks.clear();
        inner.listeners.retain(|listener| {
            let Some(queue) = listener.upgrade() else { return false };
            queue.state.lock().unwrap_or_else(|e| e.into_inner()).keys.clear();
            true
        });
    }

    pub(super) fn subscribe(&self, wake: Option<SharedMotionWake>, keys: HashMap<&'static str, std::collections::HashSet<&'static str>>) -> MotionSharedSubscription {
        let queue = std::sync::Arc::new(SharedMotionQueue { state: std::sync::Mutex::new(SharedMotionQueueState { events: Vec::new(), keys }), wake });
        self.0.lock().unwrap_or_else(|e| e.into_inner()).listeners.push(std::sync::Arc::downgrade(&queue));
        MotionSharedSubscription { registry: self.clone(), queue }
    }
}

pub(super) struct MotionSharedSubscription {
    registry: MotionSharedValues,
    queue: std::sync::Arc<SharedMotionQueue>,
}

impl Clone for MotionSharedSubscription {
    fn clone(&self) -> Self {
        let mut inner = self.registry.0.lock().unwrap_or_else(|e| e.into_inner());
        let pending = self.queue.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let queue = std::sync::Arc::new(SharedMotionQueue { state: std::sync::Mutex::new(pending), wake: self.queue.wake.clone() });
        inner.listeners.push(std::sync::Arc::downgrade(&queue));
        Self { registry: self.registry.clone(), queue }
    }
}

impl Drop for MotionSharedSubscription {
    fn drop(&mut self) {
        let target = std::sync::Arc::downgrade(&self.queue);
        self.registry.0.lock().unwrap_or_else(|e| e.into_inner()).listeners
            .retain(|listener| !listener.ptr_eq(&target) && listener.strong_count() > 0);
    }
}

#[derive(Clone)]
pub(super) enum MotionTargetPattern {
    Fast(regex::Regex),
    Advanced(fancy_regex::Regex),
}

#[derive(Clone)]
pub(super) struct MotionPropertyKeyCandidate {
    frame: u8,
    value: f32,
    unit: MotionDimensionUnit,
    keyset: usize,
    order: usize,
    fit: Option<bool>,
    pattern: Option<(Option<MotionTargetPattern>, bool)>,
}

#[derive(Clone)]
pub(super) struct MotionSelectedPropertyKeys {
    keys: Vec<(f32, f32)>,
    units: Vec<MotionDimensionUnit>,
    linear: bool,
    active: bool,
}

#[derive(Clone)]
pub(super) struct MotionCustomKeyCandidate {
    frame: u8,
    value: MotionCustomValue,
    keyset: usize,
    order: usize,
    fit: Option<bool>,
    seed: bool,
    pattern: Option<(Option<MotionTargetPattern>, bool)>,
}

#[derive(Clone)]
pub(super) struct MotionSelectedCustomKeys {
    keys: Vec<(f32, MotionCustomValue)>,
    linear: bool,
}

#[derive(Clone)]
pub(super) struct MotionCycleKeyCandidate {
    key: MotionCycleKey,
    unit: MotionOffsetUnit,
    wave: MotionWave,
    keyset: usize,
    order: usize,
    pattern: Option<(Option<MotionTargetPattern>, bool)>,
}

#[derive(Clone)]
pub(super) struct MotionSelectedCycleKeys {
    keys: Vec<MotionCycleKey>,
    units: Vec<MotionOffsetUnit>,
    wave: MotionWave,
    linear: bool,
}

impl MotionTargetPattern {
    fn is_match(&self, value: &str) -> bool {
        match self {
            Self::Fast(pattern) => pattern.is_match(value),
            Self::Advanced(pattern) => pattern.is_match(value).unwrap_or(false),
        }
    }
}

// Java's Pattern quotes literal runs with \Q...\E. Its predefined character
// classes are ASCII by default, unlike Rust's Unicode-aware Perl classes.
fn motion_java_pattern(pattern: &str) -> String {
    let mut chars = pattern.chars().peekable();
    let mut output = String::new();
    let mut in_class = false;
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            output.push(ch);
            // Java's standalone case-insensitive flag folds ASCII unless
            // UNICODE_CASE is enabled. Rust's default `i` folds Unicode.
            if ch == '(' && !in_class && chars.peek() == Some(&'?') {
                let mut lookahead = chars.clone();
                lookahead.next();
                let flags: String = lookahead.by_ref().take_while(|c| matches!(c, 'i' | 'm' | 's' | 'x' | '-')).collect();
                // Leave unsupported Java flags intact; in particular Java's
                // unicode-case flag `u` has a different meaning from Rust's.
                let end = chars.clone().skip(1 + flags.len()).next();
                let mut sections = flags.split('-');
                let enabled = sections.next().unwrap_or("");
                let disabled = sections.next();
                if enabled.contains('i') && sections.next().is_none()
                    && disabled.is_none_or(|part| !part.is_empty()) && matches!(end, Some(')' | ':')) {
                    chars.next(); // '?'
                    for _ in 0..flags.len() { chars.next(); }
                    output.push('?');
                    output.push_str(&flags);
                    output.push_str(if disabled.is_some() { "u" } else { "-u" });
                    continue;
                }
            }
            if ch == '[' && !in_class { in_class = true; }
            else if ch == ']' && in_class { in_class = false; }
        } else if chars.peek() == Some(&'Q') {
            chars.next();
            let mut quoted = String::new();
            while let Some(next) = chars.next() {
                if next == '\\' && chars.peek() == Some(&'E') {
                    chars.next();
                    break;
                }
                quoted.push(next);
            }
            output.push_str(&regex::escape(&quoted));
        } else if let Some(class) = chars.peek().and_then(|next| match next {
            'w' => Some("word"), 'W' => Some("^word"),
            'd' => Some("digit"), 'D' => Some("^digit"),
            's' => Some("space"), 'S' => Some("^space"),
            _ => None,
        }) {
            chars.next();
            if !in_class { output.push('['); }
            output.push_str("[:");
            output.push_str(class);
            output.push_str(":]");
            if !in_class { output.push(']'); }
        } else {
            output.push(ch);
            if let Some(next) = chars.next() {
                output.push(next);
            }
        }
    }
    output
}

const NESTED_SCROLL_IDLE: f64 = 0.12;

/// A two-endpoint scene generated by the Android XML importer.
#[derive(Clone, Copy)]
pub struct MotionScene {
    pub end: &'static Node,
    pub duration: f64,
    pub easing: MotionEasing,
    pub path_arc: MotionPathArc,
    pub child_path_arcs: &'static [(&'static str, MotionPathArc)],
    pub stagger: f32,
    pub auto_transition: MotionAutoTransition,
    pub stagger_weights: &'static [Option<f32>],
    pub on_click: &'static [MotionClick],
    pub swipe: Option<MotionSwipe>,
    pub property_tracks: &'static [MotionPropertyTrack],
    pub custom_tracks: &'static [MotionCustomTrack],
    pub visibility_modes: &'static [(&'static str, bool, bool)],
    pub cycles: &'static [MotionCycleTrack],
    pub time_cycles: &'static [MotionCycleTrack],
    pub position_tracks: &'static [MotionPositionTrack],
    pub key_triggers: &'static [MotionKeyTrigger],
    pub pivot_targets: &'static [(&'static str, &'static str)],
    pub path_rotations: &'static [(&'static str, f32, f32)],
    pub quantizers: &'static [MotionQuantizer],
    pub relative_targets: &'static [(&'static str, &'static str)],
}

#[derive(Clone, Copy)]
pub struct MotionSwipe {
    pub direction: MotionSwipeDirection,
    pub threshold: f32,
    pub drag_scale: f32,
    pub max_acceleration: f32,
    pub max_velocity: f32,
    pub nested_scroll_flags: u8,
    pub move_when_scroll_at_top: bool,
    pub spring: Option<MotionSpringConfig>,
    pub anchor: Option<&'static str>,
    pub rotation_center: Option<&'static str>,
    pub side: MotionSwipeSide,
    pub region: Option<&'static str>,
    pub bounds: Option<&'static str>,
    pub release: MotionSwipeRelease,
}

#[derive(Clone, Copy)]
pub enum MotionSwipeDirection {
    Up,
    Down,
    Left,
    Right,
    Start,
    End,
    Clockwise,
    Anticlockwise,
}

impl MotionSwipeDirection {
    fn axis_and_sign(self, rtl: bool) -> (usize, f32) {
        use MotionSwipeDirection::*;
        match self {
            Up => (1, -1.0),
            Down => (1, 1.0),
            Left | Anticlockwise => (0, -1.0),
            Right | Clockwise => (0, 1.0),
            Start if !rtl => (0, -1.0),
            End if rtl => (0, -1.0),
            Start | End => (0, 1.0),
        }
    }

    fn rotates(self) -> bool {
        matches!(self, Self::Clockwise | Self::Anticlockwise)
    }
}

fn pointer_angle(point: [f32; 2], center: [f32; 2]) -> Option<f32> {
    let x = point[0] - center[0];
    let y = point[1] - center[1];
    (x.hypot(y) > 0.001).then(|| y.atan2(x))
}

fn shortest_angle(end: f32, start: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (end - start + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Copy)]
pub enum MotionSwipeSide {
    Top,
    Left,
    Right,
    Bottom,
    Middle,
    Start,
    End,
}

#[derive(Clone, Copy, PartialEq)]
pub enum MotionSwipeRelease {
    Auto,
    Start,
    End,
    Stop,
    Decelerate,
    DecelerateAndComplete,
    NeverToStart,
    NeverToEnd,
}

#[derive(Clone, Copy)]
struct MotionDeceleration {
    origin: f32,
    velocity: f32,
    acceleration: f32,
    started: f64,
}

impl MotionDeceleration {
    fn stop_position(self) -> f32 {
        self.origin + self.velocity * self.velocity.abs() / (2.0 * self.acceleration)
    }

    fn sample(self, now: f64) -> f32 {
        let elapsed =
            ((now - self.started).max(0.0) as f32).min(self.velocity.abs() / self.acceleration);
        self.origin
            + elapsed * (self.velocity - 0.5 * self.acceleration.copysign(self.velocity) * elapsed)
    }

    fn velocity(self, now: f64) -> f32 {
        let elapsed = ((now - self.started).max(0.0) as f32)
            .min(self.velocity.abs() / self.acceleration);
        self.velocity - self.acceleration.copysign(self.velocity) * elapsed
    }

    fn bounded_sample(self, now: f64) -> (f32, bool) {
        let position = self.sample(now);
        let velocity = self.velocity(now);
        if velocity > 0.0 && position >= 1.0 { (1.0, true) }
        else if velocity < 0.0 && position <= 0.0 { (0.0, true) }
        else { (position, false) }
    }
}

#[derive(Clone, Copy)]
pub struct MotionSpringConfig {
    pub mass: f64,
    pub stiffness: f64,
    pub damping: f64,
    pub threshold: f64,
    pub bounce_start: bool,
    pub bounce_end: bool,
}

#[derive(Clone, Copy)]
struct MotionSpring {
    config: MotionSpringConfig,
    position: f32,
    velocity: f32,
    started: f64,
    last_elapsed: f32,
}

impl MotionSpring {
    fn advance(&mut self, now: f64, target: f32) -> (f32, bool) {
        let target = f64::from(target);
        let current_elapsed = (now - self.started).max(0.0) as f32;
        let elapsed = f64::from((current_elapsed - self.last_elapsed).max(0.0));
        self.last_elapsed = current_elapsed;
        let config = self.config;
        let mass = f64::from(config.mass as f32);
        let stiffness = f64::from(config.stiffness as f32);
        let damping = f64::from(config.damping as f32);
        let frequency_squared = stiffness / mass;
        let energy = |position: f32, velocity: f32| {
            let (position, velocity) = (f64::from(position), f64::from(velocity));
            (position - target).hypot(velocity / frequency_squared.sqrt())
        };
        // AndroidX uses this oversampling rule and stores position/velocity as floats.
        let steps = if elapsed > 0.0 { (1.0 + 9.0 / (frequency_squared.sqrt() * elapsed * 4.0)).floor().clamp(1.0, 4096.0) as usize } else { 0 };
        let step = if steps == 0 { 0.0 } else { elapsed / steps as f64 };
        for _ in 0..steps {
            let (position, velocity) = (f64::from(self.position), f64::from(self.velocity));
            let acceleration = (-stiffness * (position - target) - damping * velocity) / mass;
            let half_velocity = velocity + acceleration * step / 2.0;
            let half_position = position + step * half_velocity / 2.0 - target;
            let change = (-half_position * stiffness - half_velocity * damping) / mass * step;
            let average_velocity = velocity + change / 2.0;
            self.velocity += change as f32;
            self.position += (average_velocity * step) as f32;
            if self.position < 0.0 && config.bounce_start {
                self.position = -self.position;
                self.velocity = -self.velocity;
            }
            if self.position > 1.0 && config.bounce_end {
                self.position = 2.0 - self.position;
                self.velocity = -self.velocity;
            }
        }
        let stopped = energy(self.position, self.velocity) <= f64::from(config.threshold as f32);
        if stopped {
            // SpringStopEngine.getInterpolation snaps its internal position,
            // so a later reuse begins from the destination as well.
            self.position = target as f32;
        }
        (self.position, stopped)
    }
}

#[derive(Clone, Copy)]
enum MotionReleaseProfile {
    Decelerate(MotionDeceleration),
    Complete(MotionCompletion),
    Spring(MotionSpring),
}

#[derive(Clone, Copy)]
struct MotionCompletion {
    origin: f32,
    direction: f32,
    started: f64,
    durations: [f32; 3],
    velocities: [f32; 4],
    ends: [f32; 3],
    stages: u8,
    stage3_end: f32,
}

impl MotionCompletion {
    fn new(release: MotionDeceleration, target: f32, duration: f32, max_velocity: f32, previous_stage3_end: f32) -> Self {
        let direction = if release.origin > target { -1.0 } else { 1.0 };
        let distance = (target - release.origin).abs();
        let acceleration = release.acceleration;
        let velocity = release.velocity * direction;
        let velocity = if velocity == 0.0 { 0.0001 } else { velocity };
        let brake_time = velocity / acceleration;
        let brake_distance = brake_time * velocity / 2.0;
        let mut result = Self { origin: release.origin, direction, started: release.started,
            durations: [0.0; 3], velocities: [velocity, 0.0, 0.0, 0.0],
            ends: [0.0, 0.0, previous_stage3_end], stages: 0, stage3_end: previous_stage3_end };
        if velocity < 0.0 {
            let time_to_zero = -velocity / acceleration;
            let reverse_distance = time_to_zero * velocity / 2.0;
            let peak = (acceleration * (distance - reverse_distance)).sqrt();
            if peak < max_velocity {
                result.stages = 2;
                result.velocities = [velocity, peak, 0.0, 0.0];
                result.durations = [(peak - velocity) / acceleration, peak / acceleration, 0.0];
                result.ends = [(velocity + peak) * result.durations[0] / 2.0, distance, distance];
            } else {
                result.stages = 3;
                result.velocities = [velocity, max_velocity, max_velocity, 0.0];
                result.durations[0] = (max_velocity - velocity) / acceleration;
                result.durations[2] = max_velocity / acceleration;
                let acc_distance = (velocity + max_velocity) * result.durations[0] / 2.0;
                let dec_distance = max_velocity * result.durations[2] / 2.0;
                result.durations[1] = (distance - acc_distance - dec_distance) / max_velocity;
                result.ends = [acc_distance, distance - dec_distance, distance];
            }
        } else if brake_distance >= distance {
            result.stages = 1;
            result.durations[0] = 2.0 * distance / velocity;
            result.ends[0] = distance;
        } else {
            let before_brake = distance - brake_distance;
            let cruise_time = before_brake / velocity;
            if cruise_time + brake_time < duration {
                result.stages = 2;
                result.velocities = [velocity, velocity, 0.0, 0.0];
                result.durations = [cruise_time, brake_time, 0.0];
                result.ends[0] = before_brake;
                result.ends[1] = distance;
            } else {
                let peak = (acceleration * distance + velocity * velocity / 2.0).sqrt();
                if peak < max_velocity {
                    result.stages = 2;
                    result.velocities = [velocity, peak, 0.0, 0.0];
                    result.durations = [(peak - velocity) / acceleration, peak / acceleration, 0.0];
                    result.ends[0] = (velocity + peak) * result.durations[0] / 2.0;
                    result.ends[1] = distance;
                } else {
                    result.stages = 3;
                    result.velocities = [velocity, max_velocity, max_velocity, 0.0];
                    result.durations[0] = (max_velocity - velocity) / acceleration;
                    result.durations[2] = max_velocity / acceleration;
                    let acc_distance = (velocity + max_velocity) * result.durations[0] / 2.0;
                    let dec_distance = max_velocity * result.durations[2] / 2.0;
                    result.durations[1] = (distance - acc_distance - dec_distance) / max_velocity;
                    result.ends = [acc_distance, distance - dec_distance, distance];
                }
            }
        }
        result.stage3_end = result.ends[2];
        result
    }

    fn androidx_velocity(self, now: f64) -> f32 {
        let mut time = (now - self.started).max(0.0) as f32;
        let [first, second, third] = self.durations;
        let [v1, v2, v3, _] = self.velocities;
        let velocity = if time <= first { v1 + (v2 - v1) * time / first }
            else if self.stages == 1 { 0.0 }
            else {
                time -= first;
                if time < second { v2 + (v3 - v2) * time / second }
                else if self.stages == 2 { self.ends[1] }
                else {
                    time -= second;
                    if time < third { v3 - v3 * time / third } else { self.ends[2] }
                }
            };
        velocity * self.direction
    }

    fn androidx_is_stopped(self, now: f64) -> bool {
        let elapsed = (now - self.started).max(0.0) as f32;
        self.androidx_velocity(now) < 0.00001 && (self.stage3_end - elapsed).abs() < 0.00001
    }

    fn androidx_bounded_position(self, now: f64, position: f32) -> f32 {
        let velocity = self.androidx_velocity(now);
        if velocity > 0.0 && position >= 1.0 { 1.0 }
        else if velocity < 0.0 && position <= 0.0 { 0.0 }
        else { position }
    }

    fn sample(self, now: f64) -> (f32, bool) {
        let mut time = (now - self.started).max(0.0) as f32;
        let [first, second, third] = self.durations;
        let [v1, v2, v3, _] = self.velocities;
        let (distance, done) = if time <= first {
            (v1 * time + (v2 - v1) * time * time / (2.0 * first), false)
        } else if self.stages == 1 { (self.ends[0], true) }
        else {
            time -= first;
            if time < second {
                (self.ends[0] + v2 * time + (v3 - v2) * time * time / (2.0 * second), false)
            } else if self.stages == 2 { (self.ends[1], true) }
            else {
                time -= second;
                if time <= third {
                    (self.ends[1] + v3 * time - v3 * time * time / (2.0 * third), false)
                } else { (self.ends[2], true) }
            }
        };
        (self.origin + distance * self.direction, done)
    }
}

#[derive(Clone, Copy)]
struct MotionDrag {
    point: [f32; 2],
    time: f64,
    pointer_velocity: f32,
    claimed: bool,
    eligible: bool,
    nested_child: Option<&'static str>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct MotionHitTransform {
    pub clip: Rect,
    pub origin: [f32; 2],
    pub translate: [f32; 2],
    pub scale: [f32; 2],
    pub angle: f32,
    pub projective: Option<crate::projective::ProjectiveTransform>,
}

impl LayoutState {
    /// Set a View camera distance using Android's `View.setCameraDistance`
    /// units. Negative values are accepted as their absolute magnitude.
    /// Zero and non-finite distances cannot produce a finite projection.
    pub fn set_view_camera_distance(&mut self, id: &str, distance: f32) -> bool {
        if id.is_empty() || !distance.is_finite() || distance == 0.0 { return false; }
        let camera_distance = distance.abs() * 72.0 / (160.0 * self.effective_density());
        if !camera_distance.is_finite() || camera_distance <= 0.0 { return false; }
        self.view_camera_distance.insert(id.to_owned(), camera_distance);
        true
    }

    /// Return the camera distance in Android View units at the current density.
    pub fn view_camera_distance(&self, id: &str) -> f32 {
        self.view_camera_projection_distance(id) as f32 * (160.0 * self.effective_density()) / 72.0
    }

    /// Restore the default Skia camera distance for a View.
    pub fn reset_view_camera_distance(&mut self, id: &str) {
        self.view_camera_distance.remove(id);
    }

    pub(super) fn view_camera_projection_distance(&self, id: &str) -> f64 {
        self.view_camera_distance.get(id).map_or(576.0, |distance| f64::from(*distance))
    }

    pub(super) fn motion_descendant_signature(&self, scene: &str, time: f64) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.motion_graph_progress(scene).to_bits().hash(&mut hash);
        // A temporal interpolator may report a different progress than the
        // one currently used for layout. Cached descendant hit geometry must
        // follow both values, including when the reported value did not move.
        self.motion_playback.get(scene)
            .and_then(|playback| playback.reported_target.and(playback.retained_display_progress))
            .map(f32::to_bits).hash(&mut hash);
        self.density.to_bits().hash(&mut hash);
        self.font_scale.to_bits().hash(&mut hash);
        self.rtl.hash(&mut hash);
        for (id, value) in &self.offsets { id.hash(&mut hash); value.to_bits().hash(&mut hash); }
        for (id, value) in &self.view_translation { id.hash(&mut hash); value.map(f32::to_bits).hash(&mut hash); }
        for (id, value) in &self.view_scale { id.hash(&mut hash); value.map(f32::to_bits).hash(&mut hash); }
        for (id, value) in &self.view_camera_distance { id.hash(&mut hash); value.to_bits().hash(&mut hash); }
        for (id, value) in &self.visibility { id.hash(&mut hash); (*value as u8).hash(&mut hash); }
        for (id, value) in &self.text { id.hash(&mut hash); value.hash(&mut hash); }
        for (id, value) in &self.displayed_children { id.hash(&mut hash); value.hash(&mut hash); }
        for (id, value) in &self.selected_index { id.hash(&mut hash); value.hash(&mut hash); }
        for (id, value) in &self.table_collapsed { id.hash(&mut hash); value.hash(&mut hash); }
        for (id, value) in &self.placeholder_content { id.hash(&mut hash); value.hash(&mut hash); }
        for (id, value) in &self.fab_extended { id.hash(&mut hash); value.hash(&mut hash); }
        for (id, items) in &self.list_items { id.hash(&mut hash); items.hash(&mut hash); }
        for (id, list) in &self.expandable_lists { id.hash(&mut hash); list.revision().hash(&mut hash); list.visible_count().hash(&mut hash); }
        if self.motion_scenes.get(scene).is_some_and(|scene| !scene.time_cycles.is_empty())
            || self.motion_independent_views.keys().any(|(owner, _)| *owner == scene)
            || self.motion_set_animations.contains_key(scene)
            || self.motion_playback.get(scene).is_some_and(|playback| playback.target.is_some()) {
            time.to_bits().hash(&mut hash);
        }
        hash.finish()
    }

    fn motion_descendant_point(&self, scene: &str, target: &str, mut point: [f32; 2], clipped: bool) -> Option<[f32; 2]> {
        let path = self.motion_descendant_transforms.get(&(scene, target))?;
        for transform in path {
            if (clipped && !transform.clip.contains(point)) || transform.scale[0].abs() <= f32::EPSILON || transform.scale[1].abs() <= f32::EPSILON { return None; }
            if let Some(projective) = transform.projective {
                let mapped = projective.inverse()?.map(point.map(f64::from))?;
                point = mapped.map(|value| value as f32);
                continue;
            }
            let x = point[0] - transform.origin[0] - transform.translate[0];
            let y = point[1] - transform.origin[1] - transform.translate[1];
            let (sin, cos) = transform.angle.sin_cos();
            point = [transform.origin[0] + (cos*x + sin*y)/transform.scale[0],
                transform.origin[1] + (-sin*x + cos*y)/transform.scale[1]];
        }
        if clipped && !self.motion_descendant_clips.get(&(scene, target)).is_some_and(|clip| clip.contains(point)) { return None; }
        Some(point)
    }

    fn motion_descendant_contains(&self, scene: &str, target: &str, point: [f32; 2]) -> bool {
        self.motion_descendant_point(scene, target, point, true).is_some()
    }

    fn motion_root_swipe_contains(&self, scene: &str, bounds: Rect, point: [f32; 2]) -> bool {
        // TouchResponse.getTouchRegion reads the root's parent-relative layout
        // bounds, then compares them to MotionLayout-local event coordinates.
        let host = self.motion_root_viewports.get(scene).copied().unwrap_or_default();
        let parent = self.motion_root_parent_origins.get(scene).copied().unwrap_or([host.x, host.y]);
        let local = Rect { x: bounds.x - parent[0], y: bounds.y - parent[1], ..bounds };
        local.contains([point[0] - bounds.x, point[1] - bounds.y])
    }
}

fn motion_descendant<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    nodes.iter().find_map(|node| if node.id == id { Some(node) } else { motion_descendant(node.children, id) })
}

fn motion_scroll_descendant<'a>(nodes: &'a [Node], state: &LayoutState, axis: usize, region: Option<&str>,
    point: [f32; 2], hit: &impl Fn(&str, [f32; 2]) -> bool) -> Option<&'a Node> {
    for node in nodes.iter().rev() {
        if node.effective_visibility(state) != Visibility::Visible { continue; }
        if let Some(found) = motion_scroll_descendant(node.children, state, axis, region, point, hit) { return Some(found); }
        let recycler_horizontal = node.recycler_layout_ext().is_some_and(|ext| ext.horizontal);
        let scroll_axis = match node.kind {
            Kind::Scroll | Kind::ExpandableListView => Some(1),
            Kind::HorizontalScroll => Some(0),
            Kind::ListView | Kind::GridView => Some(usize::from(!recycler_horizontal)),
            _ => None,
        };
        if scroll_axis == Some(axis)
            && !node.id.is_empty() && region.is_none_or(|region| region == node.id)
            && hit(node.id, point) { return Some(node); }
    }
    None
}

/// Unit for an Android StateSet variant threshold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionDimensionUnit { #[default] Dp, Px, Sp }

#[derive(Clone, Copy, PartialEq)]
pub struct MotionStateVariant {
    /// Minimum width, minimum height, maximum width, maximum height; dp unless units are registered for the state.
    pub limits: [Option<f32>; 4],
}

impl MotionStateVariant {
    fn matches(self, width: f32, height: f32, units: [MotionDimensionUnit; 4], density: f32, font_scale: f32) -> bool {
        let [min_width, min_height, max_width, max_height] = std::array::from_fn(|index| self.limits[index].map(|value| match units[index] {
            MotionDimensionUnit::Dp => value,
            MotionDimensionUnit::Px => value / density,
            MotionDimensionUnit::Sp => value * font_scale,
        }));
        min_width.is_none_or(|limit| width >= limit)
            && min_height.is_none_or(|limit| height >= limit)
            && max_width.is_none_or(|limit| width <= limit)
            && max_height.is_none_or(|limit| height <= limit)
    }
}

#[derive(Clone, Copy)]
pub struct MotionResponsivePair {
    pub start: &'static Node,
    pub scene: MotionScene,
}

#[derive(Clone, Default)]
pub(super) struct MotionSourceConfig {
    child_path_arcs: &'static [(&'static str, MotionPathArc)],
    child_path_arc_override: Option<std::sync::Arc<[(&'static str, MotionPathArc)]>>,
    stagger_weights: &'static [Option<f32>],
    stagger_override: Option<std::sync::Arc<[Option<f32>]>>,
    quantizers: &'static [MotionQuantizer],
    quantizer_override: Option<std::sync::Arc<[MotionQuantizer]>>,
    relative_targets: &'static [(&'static str, &'static str)],
    relative_override: Option<std::sync::Arc<[(&'static str, &'static str)]>>,
    position_tracks: std::sync::Arc<[MotionPositionTrack]>,
}

impl MotionSourceConfig {
    fn from_scene(scene: MotionScene) -> Self {
        Self { child_path_arcs: scene.child_path_arcs, child_path_arc_override: None, stagger_weights: scene.stagger_weights, stagger_override: None,
            quantizers: scene.quantizers, quantizer_override: None, relative_targets: scene.relative_targets, relative_override: None, position_tracks: scene.position_tracks.into() }
    }
    fn apply(&self, scene: &mut MotionScene) {
        scene.child_path_arcs = self.child_path_arcs;
        scene.stagger_weights = self.stagger_weights;
        scene.quantizers = self.quantizers;
        scene.relative_targets = self.relative_targets;
    }
}

/// An editable snapshot of the direct children in a MotionLayout endpoint.
#[derive(Clone)]
pub struct MotionConstraintSet {
    children: Vec<Node>,
    original_children: Vec<Node>,
    explicit_size_fields: std::collections::HashSet<(&'static str, MotionSizeBound)>,
    tags: HashMap<&'static str, String>,
    custom: HashMap<(&'static str, &'static str), MotionCustomValue>,
    native: HashMap<(&'static str, MotionProperty), MotionNativeValue>,
    biases: HashMap<(&'static str, bool), f32>,
    percents: HashMap<(&'static str, bool), f32>,
    ratios: HashMap<&'static str, String>,
    size_bounds: HashMap<(&'static str, MotionSizeBound), MotionSizeValue>,
    pivot_targets: HashMap<&'static str, &'static str>,
    visibility_modes: HashMap<&'static str, bool>,
    source_config: MotionSourceConfig,
}

impl MotionConstraintSet {
    pub fn child_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.children.iter_mut().find(|child| child.id == id)
    }

    /// Return a child's authored or runtime starting path easing, if present.
    pub fn motion_easing(&self, id: &str) -> Option<MotionEasing> {
        self.source_config.position_tracks.iter().find(|track| track.target == id).and_then(|track| track.start_easing)
    }

    /// Return a child's explicit stagger weight, if present.
    pub fn motion_stagger(&self, id: &str) -> Option<f32> {
        let index = self.children.iter().position(|child| child.id == id)?;
        self.source_config.stagger_override.as_deref().unwrap_or(self.source_config.stagger_weights).get(index).copied().flatten()
    }

    /// Return a child's motion quantizer, if present.
    pub fn motion_quantization(&self, id: &str) -> Option<MotionQuantizer> {
        self.source_config.quantizer_override.as_deref().unwrap_or(self.source_config.quantizers)
            .iter().find(|entry| entry.target == id).copied()
    }

    /// Return a child's explicit path arc, if present.
    pub fn motion_path_arc(&self, id: &str) -> Option<MotionPathArc> {
        self.source_config.child_path_arc_override.as_deref().unwrap_or(self.source_config.child_path_arcs)
            .iter().find_map(|&(target, arc)| (target == id).then_some(arc))
    }

    /// Return a child's relative-motion anchor, if present.
    pub fn motion_relative_to(&self, id: &str) -> Option<&'static str> {
        self.source_config.relative_override.as_deref().unwrap_or(self.source_config.relative_targets)
            .iter().find_map(|&(target, anchor)| (target == id).then_some(anchor))
    }

    /// Set or clear the easing applied to a direct child's motion path.
    pub fn set_motion_easing(&mut self, id: &str, easing: Option<MotionEasing>) -> bool {
        if easing.is_some_and(|value| !value.valid_runtime()) { return false; }
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        let mut tracks = self.source_config.position_tracks.to_vec();
        if let Some(track) = tracks.iter_mut().find(|track| track.target == child.id) {
            track.start_easing = easing;
        } else if easing.is_some() {
            tracks.push(MotionPositionTrack { target: child.id, start_easing: easing, linear: false, keys: &[] });
        }
        self.source_config.position_tracks = tracks.into();
        true
    }

    /// Set or clear a direct child's explicit motion stagger weight.
    pub fn set_motion_stagger(&mut self, id: &str, weight: Option<f32>) -> bool {
        if weight.is_some_and(|value| !value.is_finite() || value.abs() > 1e30) { return false; }
        let Some(index) = self.children.iter().position(|child| child.id == id) else { return false };
        let mut weights = self.source_config.stagger_override.as_deref()
            .unwrap_or(self.source_config.stagger_weights).to_vec();
        weights.resize(self.children.len(), None);
        weights[index] = weight;
        self.source_config.stagger_override = Some(weights.into());
        true
    }

    /// Set or clear progress quantization for a direct child.
    pub fn set_motion_quantization(&mut self, id: &str, steps: Option<u32>, phase: f32, easing: Option<MotionEasing>) -> bool {
        if steps.is_some_and(|steps| steps == 0 || steps > i32::MAX as u32)
            || !phase.is_finite() || phase.abs() > 1_000_000.0
            || easing.is_some_and(|value| !value.valid_runtime()) { return false; }
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        let mut quantizers = self.source_config.quantizer_override.as_deref().unwrap_or(self.source_config.quantizers).to_vec();
        quantizers.retain(|entry| entry.target != child.id);
        if let Some(steps) = steps { quantizers.push(MotionQuantizer { target: child.id, steps, phase, easing }); }
        self.source_config.quantizer_override = Some(quantizers.into());
        true
    }

    /// Set or clear a direct child's path arc override.
    pub fn set_motion_path_arc(&mut self, id: &str, arc: Option<MotionPathArc>) -> bool {
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        let mut arcs = self.source_config.child_path_arc_override.as_deref().unwrap_or(self.source_config.child_path_arcs).to_vec();
        arcs.retain(|(target, _)| *target != child.id);
        if let Some(arc) = arc { arcs.push((child.id, arc)); }
        self.source_config.child_path_arc_override = Some(arcs.into());
        true
    }

    /// Set or clear a direct child's relative-motion anchor.
    pub fn set_motion_relative_to(&mut self, id: &str, anchor: Option<&str>) -> bool {
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        let anchor = match anchor {
            Some(id) => match self.children.iter().find(|candidate| candidate.id == id && candidate.id != child.id) {
                Some(candidate) => Some(candidate.id), None => return false,
            },
            None => None,
        };
        let mut targets = self.source_config.relative_override.as_deref().unwrap_or(self.source_config.relative_targets).to_vec();
        targets.retain(|(target, _)| *target != child.id);
        if let Some(anchor) = anchor {
            let mut cursor = anchor;
            let mut visited = std::collections::HashSet::new();
            loop {
                if !visited.insert(cursor) { return false; }
                if cursor == child.id { return false; }
                match targets.iter().find(|(target, _)| *target == cursor) {
                    Some((_, next)) => cursor = next,
                    None => { targets.push((child.id, anchor)); break; }
                }
            }
        }
        self.source_config.relative_override = Some(targets.into());
        true
    }

    /// Set a direct child's endpoint visibility in this snapshot.
    pub fn set_visibility(&mut self, id: &str, visibility: Visibility) -> bool {
        let Some(child) = self.children.iter_mut().find(|child| child.id == id) else { return false };
        child.visibility = visibility;
        true
    }

    /// Return whether this snapshot ignores endpoint visibility changes.
    pub fn visibility_mode_ignored(&self, id: &str) -> Option<bool> {
        self.children.iter().any(|child| child.id == id).then(|| self.visibility_modes.get(id).copied().unwrap_or(false))
    }

    /// Set whether a direct child's endpoint visibility changes are ignored.
    pub fn set_visibility_mode_ignored(&mut self, id: &str, ignored: bool) -> bool {
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        if ignored { self.visibility_modes.insert(child.id, true); }
        else { self.visibility_modes.remove(child.id); }
        true
    }

    /// Set or clear a child's constraint tag in this snapshot.
    pub fn set_constraint_tag(&mut self, id: &str, tag: Option<&str>) -> bool {
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        if let Some(tag) = tag {
            self.tags.insert(child.id, tag.to_owned());
        } else {
            self.tags.remove(child.id);
        }
        true
    }

    pub fn constraint_tag(&self, id: &str) -> Option<&str> {
        self.tags.get(id).map(String::as_str)
    }

    /// Set or clear a direct child's pivot target in this snapshot.
    pub fn set_pivot_target(&mut self, id: &str, target: Option<&str>) -> bool {
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        if let Some(target) = target {
            let Some(target) = self.children.iter().find(|candidate| candidate.id == target && candidate.id != child.id) else { return false };
            self.pivot_targets.insert(child.id, target.id);
        } else {
            self.pivot_targets.remove(child.id);
        }
        true
    }

    pub fn pivot_target(&self, id: &str) -> Option<&'static str> {
        self.pivot_targets.get(id).copied()
    }

    /// Set or clear a direct child's horizontal or vertical constraint bias.
    pub fn set_constraint_bias(&mut self, id: &str, horizontal: bool, value: Option<f32>) -> bool {
        if value.is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value)) { return false; }
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        if let Some(value) = value { self.biases.insert((child.id, horizontal), value); }
        else { self.biases.remove(&(child.id, horizontal)); }
        true
    }

    /// Set or clear a match-constraint percentage for one axis.
    pub fn set_constraint_percent(&mut self, id: &str, horizontal: bool, value: Option<f32>) -> bool {
        if value.is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value)) { return false; }
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        if let Some(value) = value { self.percents.insert((child.id, horizontal), value); }
        else { self.percents.remove(&(child.id, horizontal)); }
        true
    }

    /// Set or clear a direct child's dimension ratio override.
    pub fn set_constraint_ratio(&mut self, id: &str, value: Option<&str>) -> bool {
        if value.is_some_and(|value| parse_dimension_ratio(value).is_none()) { return false; }
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        if let Some(value) = value { self.ratios.insert(child.id, value.to_owned()); }
        else { self.ratios.remove(child.id); }
        true
    }

    /// Override a match-constraint limit. Zero clears the underlying limit; None removes the override.
    pub fn set_constraint_size_bound(&mut self, id: &str, bound: MotionSizeBound, value: Option<MotionSizeValue>) -> bool {
        if value.is_some_and(|v| !v.valid_for(bound)) { return false; }
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        if let Some(MotionSizeValue::Anchor(Some(target))) = value
            && target != "parent" && !self.children.iter().any(|candidate| candidate.id == target) { return false; }
        if bound == MotionSizeBound::CircleTarget && matches!(value, Some(MotionSizeValue::Anchor(Some(target))) if target == child.id) { return false; }
        if let Some(value) = value { self.size_bounds.insert((child.id, bound), value); }
        else { self.size_bounds.remove(&(child.id, bound)); }
        self.explicit_size_fields.insert((child.id, bound));
        true
    }

    /// Replace or disconnect one logical constraint anchor on a direct child.
    /// Clear the override with `set_constraint_size_bound(id, MotionSizeBound::Anchor(rule), None)`.
    pub fn set_constraint_anchor(&mut self, id: &str, rule: u16, target: Option<&str>) -> bool {
        let target = match target {
            None => None,
            Some("parent") => Some("parent"),
            Some(target) => match self.children.iter().find(|child| child.id == target) {
                Some(child) => Some(child.id), None => return false,
            },
        };
        self.set_constraint_size_bound(id, MotionSizeBound::Anchor(rule), Some(MotionSizeValue::Anchor(target)))
    }

    /// Replace or disconnect a physical left/right constraint anchor.
    /// Rules use the corresponding start/end constants; the physical side does not mirror in RTL.
    pub fn set_constraint_physical_anchor(&mut self, id: &str, rule: u16, target: Option<&str>) -> bool {
        let target = match target {
            None => None,
            Some("parent") => Some("parent"),
            Some(target) => match self.children.iter().find(|child| child.id == target) {
                Some(child) => Some(child.id), None => return false,
            },
        };
        self.set_constraint_size_bound(id, MotionSizeBound::PhysicalAnchor(rule), Some(MotionSizeValue::Anchor(target)))
    }

    /// Constrain a direct child to a circle around the parent or another direct child.
    pub fn set_constraint_circle(&mut self, id: &str, target: &str, radius: MotionNativeValue, angle: f32) -> bool {
        if !radius.finite() || !angle.is_finite() { return false; }
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        let target = if target == "parent" { "parent" } else {
            let Some(target) = self.children.iter().find(|candidate| candidate.id == target && candidate.id != child.id) else { return false };
            target.id
        };
        let id = child.id;
        for (bound, value) in [(MotionSizeBound::CircleTarget, MotionSizeValue::Anchor(Some(target))),
            (MotionSizeBound::CircleRadius, MotionSizeValue::Dimension(radius)),
            (MotionSizeBound::CircleAngle, MotionSizeValue::Angle(angle))] {
            self.size_bounds.insert((id, bound), value);
            self.explicit_size_fields.insert((id, bound));
        }
        true
    }

    /// Clear a child's circular constraint, exposing its ordinary edge constraints.
    pub fn clear_constraint_circle(&mut self, id: &str) -> bool {
        self.set_constraint_size_bound(id, MotionSizeBound::CircleTarget, Some(MotionSizeValue::Anchor(None)))
    }

    /// Set or remove an endpoint custom attribute or method value.
    pub fn set_custom_value(&mut self, id: &str, name: &'static str, value: Option<MotionCustomValue>) -> bool {
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        if let Some(value) = value { self.custom.insert((child.id, name), value); }
        else { self.custom.remove(&(child.id, name)); }
        true
    }

    pub fn custom_value(&self, id: &str, name: &str) -> Option<MotionCustomValue> {
        self.custom.get(&(id, name)).copied()
    }

    /// Set alpha or a supported planar transform or depth property on a direct child.
    pub fn set_view_property(&mut self, id: &str, property: MotionProperty, value: f32) -> bool {
        if property == MotionProperty::Alpha {
            if !value.is_finite() { return false; }
            let Some(child) = self.children.iter_mut().find(|child| child.id == id) else { return false };
            child.view_alpha = value;
            return true;
        }
        if !value.is_finite() || !matches!(property, MotionProperty::Progress | MotionProperty::Rotation | MotionProperty::RotationX | MotionProperty::RotationY | MotionProperty::ScaleX
            | MotionProperty::ScaleY | MotionProperty::TranslationX | MotionProperty::TranslationY
            | MotionProperty::TranslationZ | MotionProperty::Elevation | MotionProperty::PathRotate | MotionProperty::PivotX
            | MotionProperty::PivotY) { return false; }
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        self.native.insert((child.id, property), MotionNativeValue::Dp(value));
        true
    }

    /// Set a planar property while preserving a dimension's authored unit.
    pub fn set_view_property_value(&mut self, id: &str, property: MotionProperty, value: MotionNativeValue) -> bool {
        if property == MotionProperty::Alpha {
            return match value { MotionNativeValue::Dp(value) => self.set_view_property(id, property, value), _ => false };
        }
        if !value.finite() || !matches!(property, MotionProperty::Progress | MotionProperty::Rotation | MotionProperty::RotationX | MotionProperty::RotationY | MotionProperty::ScaleX
            | MotionProperty::ScaleY | MotionProperty::TranslationX | MotionProperty::TranslationY
            | MotionProperty::TranslationZ | MotionProperty::Elevation | MotionProperty::PathRotate | MotionProperty::PivotX
            | MotionProperty::PivotY) { return false; }
        if matches!(property, MotionProperty::Progress | MotionProperty::Rotation | MotionProperty::RotationX | MotionProperty::RotationY | MotionProperty::PathRotate | MotionProperty::ScaleX | MotionProperty::ScaleY)
            && !matches!(value, MotionNativeValue::Dp(_)) { return false; }
        let Some(child) = self.children.iter().find(|child| child.id == id) else { return false };
        self.native.insert((child.id, property), value);
        true
    }
}

#[derive(Clone)]
pub(super) struct MotionSetAnimation {
    destination: &'static str,
    listener_progress: f32,
    listener_started: bool,
    listener_time: Option<f64>,
    sample_velocity: f32,
    time_phases: HashMap<(&'static str, MotionProperty), MotionTimePhase>,
    old: std::sync::Arc<[Node]>,
    new: std::sync::Arc<[Node]>,
    old_custom: HashMap<(&'static str, &'static str), MotionCustomValue>,
    new_custom: HashMap<(&'static str, &'static str), MotionCustomValue>,
    old_native: HashMap<(&'static str, MotionProperty), MotionNativeValue>,
    new_native: HashMap<(&'static str, MotionProperty), MotionNativeValue>,
    old_pivots: HashMap<&'static str, &'static str>,
    old_source_config: MotionSourceConfig,
    old_biases: HashMap<(&'static str, bool), f32>,
    new_biases: HashMap<(&'static str, bool), f32>,
    old_percents: HashMap<(&'static str, bool), f32>,
    new_percents: HashMap<(&'static str, bool), f32>,
    old_ratios: HashMap<&'static str, String>,
    new_ratios: HashMap<&'static str, String>,
    old_size_bounds: HashMap<(&'static str, MotionSizeBound), MotionSizeValue>,
    new_size_bounds: HashMap<(&'static str, MotionSizeBound), MotionSizeValue>,
    view_transitions: Vec<MotionViewTransition>,
    triggers: Vec<(MotionKeyTrigger, MotionTriggerState)>,
    path_arc: MotionPathArc,
    easing: MotionEasing,
    duration: f64,
    started: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionCustomValue {
    Float(f32),
    DimensionDp(f32),
    DimensionPx(f32),
    DimensionSp(f32),
    PixelDimensionDp(f32),
    PixelDimensionSp(f32),
    Integer(i32),
    Color([u8; 4]),
    ColorDrawable([u8; 4]),
    Boolean(bool),
    Text(&'static str),
    Reference(&'static str),
}

/// A match-constraint dimension limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MotionSizeBound { WidthMin, WidthMax, HeightMin, HeightMax, ConstrainedWidth, ConstrainedHeight, WidthDefault, HeightDefault, HorizontalWeight, VerticalWeight, HorizontalChainStyle, VerticalChainStyle, MarginLeft, MarginTop, MarginRight, MarginBottom, MarginStart, MarginEnd, MarginBaseline, GoneMarginLeft, GoneMarginTop, GoneMarginRight, GoneMarginBottom, GoneMarginStart, GoneMarginEnd, GoneMarginBaseline, CircleTarget, CircleRadius, CircleAngle, Width, Height, Anchor(u16), PhysicalAnchor(u16) }

/// Match-constraint default sizing behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionSizeMode { Spread, Wrap, Percent }

/// Chain placement mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionChainStyle { Spread, SpreadInside, Packed }

/// A match-constraint limit, constrained-wrap flag, sizing mode, or chain setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionSizeValue { Dimension(MotionNativeValue), Wrap, Constrained(bool), Default(MotionSizeMode), Weight(f32), ChainStyle(MotionChainStyle), Margin(MotionNativeValue), LayoutDimension(MotionNativeValue), Angle(f32), Anchor(Option<&'static str>) }

impl MotionSizeValue {
    fn valid_for(self, bound: MotionSizeBound) -> bool {
        let limit = matches!(bound, MotionSizeBound::WidthMin | MotionSizeBound::WidthMax | MotionSizeBound::HeightMin | MotionSizeBound::HeightMax);
        let constrained = matches!(bound, MotionSizeBound::ConstrainedWidth | MotionSizeBound::ConstrainedHeight);
        let default = matches!(bound, MotionSizeBound::WidthDefault | MotionSizeBound::HeightDefault);
        let weight = matches!(bound, MotionSizeBound::HorizontalWeight | MotionSizeBound::VerticalWeight);
        let chain = matches!(bound, MotionSizeBound::HorizontalChainStyle | MotionSizeBound::VerticalChainStyle);
        let margin = matches!(bound, MotionSizeBound::MarginLeft | MotionSizeBound::MarginTop | MotionSizeBound::MarginRight | MotionSizeBound::MarginBottom | MotionSizeBound::MarginStart | MotionSizeBound::MarginEnd | MotionSizeBound::MarginBaseline | MotionSizeBound::GoneMarginLeft | MotionSizeBound::GoneMarginTop | MotionSizeBound::GoneMarginRight | MotionSizeBound::GoneMarginBottom | MotionSizeBound::GoneMarginStart | MotionSizeBound::GoneMarginEnd | MotionSizeBound::GoneMarginBaseline);
        match self {
            Self::Dimension(value) => (limit && value.nonnegative()) || (bound == MotionSizeBound::CircleRadius && value.finite()),
            Self::Wrap => limit,
            Self::Constrained(_) => constrained,
            Self::Default(_) => default,
            Self::Weight(value) => weight && value.is_finite(),
            Self::ChainStyle(_) => chain,
            Self::Margin(value) => margin && value.finite(),
            Self::LayoutDimension(value) => matches!(bound, MotionSizeBound::Width | MotionSizeBound::Height) && value.nonnegative(),
            Self::Angle(value) => bound == MotionSizeBound::CircleAngle && value.is_finite(),
            Self::Anchor(_) => matches!(bound, MotionSizeBound::CircleTarget | MotionSizeBound::Anchor(RULE_CONSTRAINT_START_TO_START | RULE_CONSTRAINT_START_TO_END | RULE_CONSTRAINT_END_TO_END | RULE_CONSTRAINT_END_TO_START | RULE_CONSTRAINT_TOP_TO_TOP | RULE_CONSTRAINT_TOP_TO_BOTTOM | RULE_CONSTRAINT_BOTTOM_TO_BOTTOM | RULE_CONSTRAINT_BOTTOM_TO_TOP | RULE_CONSTRAINT_BASELINE_TO_BASELINE | RULE_CONSTRAINT_BASELINE_TO_TOP | RULE_CONSTRAINT_BASELINE_TO_BOTTOM) | MotionSizeBound::PhysicalAnchor(RULE_CONSTRAINT_START_TO_START | RULE_CONSTRAINT_START_TO_END | RULE_CONSTRAINT_END_TO_END | RULE_CONSTRAINT_END_TO_START)),
        }
    }
}

/// A native transform value, with dimensions converted at render time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionNativeValue { Dp(f32), Px(f32), Sp(f32) }

impl MotionNativeValue {
    fn finite(self) -> bool {
        match self { Self::Dp(v) | Self::Px(v) | Self::Sp(v) => v.is_finite() }
    }
    fn nonnegative(self) -> bool { match self { Self::Dp(v) | Self::Px(v) | Self::Sp(v) => v.is_finite() && v >= 0.0 } }
    pub(super) fn as_dp(self, state: &LayoutState) -> f32 {
        match self {
            Self::Dp(value) => value,
            Self::Px(value) => value / state.effective_density(),
            Self::Sp(value) => value * state.effective_font_scale(),
        }
    }
}

impl MotionCustomValue {
    fn is_dimension(self) -> bool {
        matches!(self, Self::DimensionDp(_) | Self::DimensionPx(_) | Self::DimensionSp(_)
            | Self::PixelDimensionDp(_) | Self::PixelDimensionSp(_))
    }

    fn is_continuous(self) -> bool {
        !matches!(self, Self::Boolean(_) | Self::Text(_) | Self::Reference(_))
    }

    fn dimension_dp(self, density: f32, font_scale: f32) -> Self {
        match self {
            Self::DimensionDp(value) => Self::DimensionDp(value),
            Self::DimensionPx(value) => Self::DimensionDp(value / density),
            Self::DimensionSp(value) => Self::DimensionDp(value * font_scale),
            Self::PixelDimensionDp(value) => Self::DimensionDp(value * density),
            Self::PixelDimensionSp(value) => Self::DimensionDp(value * density * font_scale),
            value => value,
        }
    }

    fn compatible(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
            || (self.is_dimension() && other.is_dimension())
    }

    fn channels(self) -> [f32; 4] {
        let scalar = |value| [value, 0.0, 0.0, 0.0];
        match self {
            Self::Float(value) | Self::DimensionDp(value) | Self::DimensionPx(value)
            | Self::DimensionSp(value) | Self::PixelDimensionDp(value) | Self::PixelDimensionSp(value) => scalar(value),
            Self::Integer(value) => scalar(value as f32),
            Self::Boolean(value) => scalar(if value { 1.0 } else { 0.0 }),
            Self::Color(rgba) | Self::ColorDrawable(rgba) => std::array::from_fn(|i| {
                let value = f32::from(rgba[i]) / 255.0;
                if i < 3 { value.powf(2.2) } else { value }
            }),
            _ => [0.0; 4],
        }
    }

    fn from_channels(self, channels: [f32; 4]) -> Self {
        let rgba = || {
            std::array::from_fn(|i| {
                let value = channels[i].clamp(0.0, 1.0);
                let value = if i < 3 { value.powf(1.0 / 2.2) } else { value };
                (value * 255.0) as u8
            })
        };
        match self {
            Self::Float(_) => Self::Float(channels[0]),
            Self::DimensionDp(_) => Self::DimensionDp(channels[0]),
            Self::DimensionPx(_) => Self::DimensionPx(channels[0]),
            Self::DimensionSp(_) => Self::DimensionSp(channels[0]),
            Self::PixelDimensionDp(_) => Self::PixelDimensionDp(channels[0]),
            Self::PixelDimensionSp(_) => Self::PixelDimensionSp(channels[0]),
            Self::Integer(_) => Self::Integer(channels[0] as i32),
            Self::Boolean(_) => Self::Boolean(channels[0] > 0.5),
            Self::Color(_) => Self::Color(rgba()),
            Self::ColorDrawable(_) => Self::ColorDrawable(rgba()),
            _ => self,
        }
    }

    fn interpolate(self, end: Self, progress: f32) -> Self {
        if matches!(self, Self::Boolean(_)) || std::mem::discriminant(&self) != std::mem::discriminant(&end) {
            return self;
        }
        let a = self.channels();
        let b = end.channels();
        self.from_channels(std::array::from_fn(|i| {
            let (start, end) = (f64::from(a[i]), f64::from(b[i]));
            (start + (end - start) * f64::from(progress)) as f32
        }))
    }
}

#[derive(Clone, Copy)]
pub struct MotionCustomTrack {
    pub target: &'static str,
    pub name: &'static str,
    pub start: Option<MotionCustomValue>,
    pub end: Option<MotionCustomValue>,
    pub linear: bool,
    pub keys: &'static [(f32, MotionCustomValue)],
}

impl MotionCustomTrack {
    fn sample(self, progress: f32, density: f32, font_scale: f32) -> Option<MotionCustomValue> {
        self.sample_with_keys(self.keys, self.linear, progress, density, font_scale)
    }

    fn sample_with_keys(self, selected: &[(f32, MotionCustomValue)], linear: bool, progress: f32, density: f32, font_scale: f32) -> Option<MotionCustomValue> {
        let first = self.start.or_else(|| selected.first().map(|key| key.1)).or(self.end)?;
        let mixed_dimensions = first.is_dimension() && self.start.into_iter().chain(self.end)
            .chain(selected.iter().map(|key| key.1))
            .any(|value| value.is_dimension() && std::mem::discriminant(&value) != std::mem::discriminant(&first));
        let normalize = |value: MotionCustomValue| if mixed_dimensions { value.dimension_dp(density, font_scale) } else { value };
        if let Some(&(_, raw_sample)) = selected.first() {
            let sample = normalize(raw_sample);
            // AndroidX excludes non-continuous endpoint attributes from the spline,
            // while explicitly authored boolean KeyAttributes supply spline points.
            let boolean = matches!(sample, MotionCustomValue::Boolean(_));
            let start = usize::from(self.start.is_some() && !boolean);
            let end = usize::from(self.end.is_some() && !boolean);
            // AndroidX inserts continuous endpoint custom values into its sparse
            // spline after keys, replacing keys at the same frame.
            let skip_first = usize::from(start != 0 && selected[0].0 == 0.0);
            let skip_last = usize::from(end != 0 && selected.last().is_some_and(|key| key.0 == 1.0));
            let keys = &selected[skip_first..selected.len() - skip_last];
            let count = keys.len() + start + end;
            let point = |index: usize| {
                if index < start {
                    (0.0, normalize(self.start.unwrap()))
                } else {
                    let (time, value) = keys
                        .get(index - start)
                        .copied()
                        .unwrap_or_else(|| (1.0, self.end.unwrap()));
                    (time, normalize(value))
                }
            };
            let first = point(0);
            if count == 1 {
                return Some(first.1);
            }
            if let Some(&(_, value)) = keys.iter().find(|&&(time, _)| progress == time) {
                return Some(normalize(value));
            }
            let color = matches!(
                sample,
                MotionCustomValue::Color(_) | MotionCustomValue::ColorDrawable(_)
            );
            let channels = std::array::from_fn(|channel| {
                if channel > 0 && !color {
                    return 0.0;
                }
                sample_custom_curve(
                    count,
                    |index| {
                        let (time, value) = point(index);
                        (time, value.channels()[channel])
                    },
                    linear,
                    progress,
                )
            });
            return Some(sample.from_channels(channels));
        }
        if let (Some(start), Some(end)) = (self.start.map(normalize), self.end.map(normalize))
            && start.is_continuous() && end.is_continuous() && start.compatible(end) {
            Some(start.interpolate(end, progress))
        } else if progress <= 0.0 {
            self.start.map(normalize)
        } else if progress >= 1.0 {
            self.end.map(normalize)
        } else {
            self.start.map(normalize).map(|start| {
                self.end
                    .map_or(start, |end| start.interpolate(normalize(end), progress))
            })
        }
    }
}

/// A ViewTransition that applies a field delta to the current constraint set.
#[derive(Clone, Copy)]
pub struct MotionViewTransition {
    pub if_tag_set: Option<&'static str>,
    pub if_tag_not_set: Option<&'static str>,
    pub sets_tag: Option<&'static str>,
    pub clears_tag: Option<&'static str>,
    /// Key, comparison value, and whether equality triggers the transition.
    pub shared_value: Option<(&'static str, i32, bool)>,
    pub id: &'static str,
    pub targets: &'static [&'static str],
    pub target: &'static str,
    pub easing: MotionEasing,
    pub duration: f64,
    pub up_duration: Option<f64>,
    pub touch: Option<MotionViewTouch>,
    pub independent: bool,
    pub position_tracks: &'static [MotionPositionTrack],
    pub time_cycles: &'static [MotionCycleTrack],
    pub cycles: &'static [MotionCycleTrack],
    pub custom_tracks: &'static [MotionCustomTrack],
    pub keys: &'static [MotionPropertyTrack],
    pub all_states: bool,
    pub disabled: bool,
    pub path_arc: MotionPathArc,
    pub margins: [Option<f32>; 6],
    pub width: Option<Size>,
    pub height: Option<Size>,
    pub alpha: Option<f32>,
    pub visibility: Option<Visibility>,
}

#[derive(Clone, Copy)]
pub enum MotionViewTouch {
    Down,
    Up,
    DownUp,
}

#[derive(Clone)]
pub(super) struct MotionIndependentView {
    transition: MotionViewTransition,
    order: u64,
    captured_view: Option<MotionViewSample>,
    captured_nested: Option<(ViewTransformSpec, [f32; 2], f32, [f32; 2], f32)>,
    captured_nested_depth: Option<([f32; 2], f32)>,
    collision_pose: Option<(Rect, Rect)>,
    triggers: Vec<(MotionKeyTrigger, MotionTriggerState)>,
    time_phases: HashMap<MotionProperty, MotionTimePhase>,
    time_values: HashMap<MotionProperty, MotionCustomValue>,
    last_pointer: Option<[f32; 2]>,
    last_frame: Option<f64>,
    progress: f32,
    position_baseline: Option<(Rect, Rect)>,
    reported_forward: bool,
    reversing: bool,
}

impl MotionIndependentView {
    pub(super) fn has_collision_triggers(&self) -> bool {
        self.triggers.iter().any(|(trigger, _)| trigger.collision.is_some())
    }
}

fn motion_independent_overlay<'a>(state: &'a LayoutState, scene: &'static str, target: &'static str) -> Option<&'a MotionIndependentView> {
    state.motion_independent_views.get(&(scene, target))
        .or_else(|| state.motion_finished_independent.get(&(scene, target)))
}

fn motion_view_adjusted_progress(transition: MotionViewTransition, target: &str, progress: f32) -> f32 {
    transition.position_tracks.iter().find(|track| track.target.is_empty() || track.target == target)
        .map_or(progress, |track| track.eased_progress(progress))
}

impl MotionViewTransition {
    fn replaced_size_fields(self) -> [Option<MotionSizeBound>; 8] {
        let margins = [MotionSizeBound::MarginLeft, MotionSizeBound::MarginTop, MotionSizeBound::MarginRight,
            MotionSizeBound::MarginBottom, MotionSizeBound::MarginStart, MotionSizeBound::MarginEnd];
        let mut fields = [None; 8];
        fields[0] = self.width.map(|_| MotionSizeBound::Width);
        fields[1] = self.height.map(|_| MotionSizeBound::Height);
        for (index, margin) in self.margins.into_iter().enumerate() {
            fields[index + 2] = margin.map(|_| margins[index]);
        }
        fields
    }

    fn apply(self, children: &mut [Node]) -> bool {
        let Some(child) = children.iter_mut().find(|child| child.id == self.target) else {
            return false;
        };
        for (field, value) in child.margin.iter_mut().zip(self.margins) {
            if let Some(value) = value {
                *field = value;
            }
        }
        for (field, value) in child
            .margin_relative
            .iter_mut()
            .zip(self.margins[4..].iter().copied())
        {
            if value.is_some() {
                *field = value;
            }
        }
        if let Some(width) = self.width {
            child.width = width;
        }
        if let Some(height) = self.height {
            child.height = height;
        }
        if let Some(alpha) = self.alpha {
            child.view_alpha = alpha;
        }
        if let Some(visibility) = self.visibility {
            child.visibility = visibility;
        }
        true
    }
}

/// One named edge between two inline constraint sets.
#[derive(Clone, Copy)]
pub struct MotionTransition {
    pub id: &'static str,
    pub start_state: &'static str,
    pub end_state: &'static str,
    pub disabled: bool,
    pub start_variants: &'static [MotionStateVariant],
    pub end_variants: &'static [MotionStateVariant],
    pub responsive_pairs: &'static [MotionResponsivePair],
    pub disable_intra_auto: bool,
    pub start: &'static Node,
    pub scene: MotionScene,
}

#[derive(Clone, Copy)]
pub struct MotionQuantizer {
    pub target: &'static str,
    pub steps: u32,
    pub phase: f32,
    pub easing: Option<MotionEasing>,
}

impl MotionQuantizer {
    fn sample(self, progress: f32) -> f32 {
        if self.steps == 0 {
            return progress;
        }
        let span = 1.0 / self.steps as f32;
        let base = (progress / span).floor() * span;
        let within = ((progress % span) / span + self.phase) % 1.0;
        let fraction = self.easing.map_or_else(
            || if within > 0.5 { 1.0 } else { 0.0 },
            |curve| curve.sample_quantized(within),
        );
        base + span * fraction
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionKeyTrigger {
    pub target: &'static str,
    pub receiver: &'static str,
    pub id: &'static str,
    pub threshold: f32,
    pub slack: f32,
    pub collision: Option<&'static str>,
    pub post_layout: bool,
    pub on_cross: &'static str,
    pub on_positive: &'static str,
    pub on_negative: &'static str,
    pub view_transitions: [Option<&'static str>; 3],
    /// Typed custom callbacks in negative, positive, and general crossing order.
    pub custom: [&'static [(&'static str, MotionCustomValue)]; 3],
}

impl MotionKeyTrigger {
    fn same_definition(self, other: Self) -> bool {
        if self.threshold.is_nan() && other.threshold.is_nan() {
            MotionKeyTrigger { threshold: 0.0, ..self } == MotionKeyTrigger { threshold: 0.0, ..other }
        } else {
            self == other
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MotionTriggerEvent {
    pub scene: &'static str,
    pub trigger: MotionKeyTrigger,
    pub progress: f32,
    pub cross: bool,
    pub positive: bool,
    pub negative: bool,
}

impl MotionTriggerEvent {
    /// Custom attribute and method payloads for the directions that fired.
    pub fn custom_callbacks(self) -> impl Iterator<Item = (&'static str, MotionCustomValue)> {
        [self.negative, self.positive, self.cross]
            .into_iter()
            .zip(self.trigger.custom)
            .filter(|(fired, _)| *fired)
            .flat_map(|(_, payload)| payload.iter().copied())
    }
}

#[derive(Clone, Copy)]
pub(super) struct MotionTriggerState {
    progress: f32,
    armed: [bool; 3],
}

impl Default for MotionTriggerState {
    fn default() -> Self {
        Self {
            progress: 0.0,
            armed: [true; 3],
        }
    }
}

impl MotionTriggerState {
    fn evaluate_collision(&mut self, intersects: bool) -> [bool; 3] {
        let [cross, positive, negative] = self.armed;
        self.armed = [!intersects, !intersects, intersects];
        if intersects {
            [cross, positive, false]
        } else {
            [!cross, false, negative]
        }
    }

    fn evaluate(&mut self, trigger: MotionKeyTrigger, progress: f32) -> [bool; 3] {
        let offset = progress - trigger.threshold;
        let crossing = offset * (self.progress - trigger.threshold) < 0.0;
        self.progress = progress;
        let mut fired = [false; 3];
        for ((armed, result), valid) in self.armed.iter_mut().zip(&mut fired).zip([
            crossing,
            crossing && offset > 0.0,
            crossing && offset < 0.0,
        ]) {
            if *armed {
                *result = valid;
                *armed = !valid;
            } else if offset.abs() > trigger.slack {
                *armed = true;
            }
        }
        fired
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum MotionProperty {
    Custom(&'static str),
    Progress,
    Alpha,
    Elevation,
    TranslationZ,
    Rotation,
    RotationX,
    RotationY,
    PathRotate,
    ScaleX,
    ScaleY,
    TranslationX,
    TranslationY,
    PivotX,
    PivotY,
}

#[derive(Clone, Copy)]
pub struct MotionPropertyTrack {
    pub target: &'static str,
    pub property: MotionProperty,
    pub linear: bool,
    pub keys: &'static [(f32, f32)],
}

impl MotionPropertyTrack {
    fn sample(self, start: f32, end: f32, t: f32) -> f32 {
        self.sample_with_keys(self.keys, self.linear, start, end, t)
    }

    fn sample_with_keys(self, keys: &[(f32, f32)], linear: bool, start: f32, end: f32, t: f32) -> f32 {
        let add_start = usize::from(keys.first().is_none_or(|key| key.0 != 0.0));
        let add_end = usize::from(keys.last().is_none_or(|key| key.0 != 1.0));
        let count = keys.len() + add_start + add_end;
        let point = |index: usize| {
            if index < add_start {
                (0.0, start)
            } else {
                keys
                    .get(index - add_start)
                    .copied()
                    .unwrap_or((1.0, end))
            }
        };
        sample_curve(count, point, linear, t)
    }
}

// Match SplineSet.Sort's quicksort and first-value deduplication, including
// endpoint points inserted after the authored keys by MotionController.
fn motion_native_spline_keys(candidates: &[&MotionPropertyKeyCandidate]) -> MotionSelectedPropertyKeys {
    let mut ordered = candidates.to_vec();
    ordered.sort_by_key(|key| (key.keyset, key.pattern.is_some(), key.order));
    let linear = ordered.iter().filter_map(|key| key.fit).last().unwrap_or(false);
    let mut points: Vec<(u8, Option<(f32, MotionDimensionUnit)>)> = ordered.iter().map(|key| (key.frame, Some((key.value, key.unit)))).collect();
    points.extend([(0, None), (100, None)]);
    let mut stack = vec![(0, points.len() - 1)];
    while let Some((low, high)) = stack.pop() {
        if low >= high { continue; }
        let pivot = points[high].0;
        let mut next = low;
        for index in low..high {
            if points[index].0 <= pivot {
                points.swap(index, next);
                next += 1;
            }
        }
        points.swap(next, high);
        if next > low { stack.push((low, next - 1)); }
        if next < high { stack.push((next + 1, high)); }
    }
    let mut last = None;
    let mut units = Vec::new();
    let keys = points.into_iter().filter_map(|(frame, value)| {
        if last == Some(frame) { return None; }
        last = Some(frame);
        value.map(|(value, unit)| { units.push(unit); (f32::from(frame) / 100.0, value) })
    }).collect();
    MotionSelectedPropertyKeys { keys, units, linear, active: !candidates.is_empty() }
}

// Waveforms and period integration adapted from AndroidX ConstraintLayout.
// Copyright (C) 2020 The Android Open Source Project.
// SPDX-License-Identifier: Apache-2.0
#[derive(Clone, Copy)]
pub enum MotionWave {
    Sin,
    Square,
    Triangle,
    Sawtooth,
    ReverseSawtooth,
    Cos,
    Bounce,
    Custom(&'static [f32]),
    /// Wave with the authored unit of each key's offset, in key order.
    WithOffsetUnits(&'static MotionWave, &'static [MotionOffsetUnit]),
}

#[derive(Clone, Copy)]
pub enum MotionOffsetUnit { Number, Px, Dp, Sp }

impl MotionWave {
    fn sample_cycle(self, phase: f64, turns: f64) -> f64 {
        let angle = phase + turns;
        match self {
            Self::Sin => (std::f64::consts::TAU * angle).sin(),
            Self::Square => {
                let difference = 0.5 - angle % 1.0;
                if difference == 0.0 { 0.0 } else { difference.signum() }
            }
            Self::Triangle => 1.0 - ((angle * 4.0 + 1.0) % 4.0 - 2.0).abs(),
            Self::Sawtooth => (angle * 2.0 + 1.0) % 2.0 - 1.0,
            Self::ReverseSawtooth => 1.0 - (angle * 2.0 + 1.0) % 2.0,
            Self::Cos => (std::f64::consts::TAU * (phase + angle)).cos(),
            Self::Bounce => { let x = 1.0 - ((angle * 4.0) % 4.0 - 2.0).abs(); 1.0 - x * x }
            Self::Custom(values) => sample_extended_spline_double(values, angle % 1.0),
            Self::WithOffsetUnits(wave, _) => return wave.sample_cycle(phase, turns),
        }
    }

    fn sample(self, phase: f32, turns: f32) -> f32 {
        let angle = phase + turns;
        let tau = std::f32::consts::TAU;
        match self {
            Self::Sin => (tau * angle).sin(),
            Self::Square => {
                let difference = 0.5 - angle % 1.0;
                if difference == 0.0 {
                    0.0
                } else {
                    difference.signum()
                }
            }
            Self::Triangle => 1.0 - ((angle * 4.0 + 1.0) % 4.0 - 2.0).abs(),
            Self::Sawtooth => (angle * 2.0 + 1.0) % 2.0 - 1.0,
            Self::ReverseSawtooth => 1.0 - (angle * 2.0 + 1.0) % 2.0,
            Self::Cos => (tau * (phase + angle)).cos(),
            Self::Custom(values) => sample_extended_spline(values, angle % 1.0),
            Self::WithOffsetUnits(wave, _) => wave.sample(phase, turns),
            Self::Bounce => {
                let x = 1.0 - ((angle * 4.0) % 4.0 - 2.0).abs();
                1.0 - x * x
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct MotionCycleKey {
    pub progress: f32,
    pub amplitude: MotionCustomValue,
    pub period: f32,
    pub offset: f32,
    pub phase: f32,
}

#[derive(Clone, Copy)]
pub struct MotionCycleTrack {
    pub target: &'static str,
    pub property: MotionProperty,
    pub wave: MotionWave,
    /// Selects the envelope fit for time cycles. Progress cycles use AndroidX's spline fit.
    pub linear: bool,
    pub keys: &'static [MotionCycleKey],
}

impl MotionCycleTrack {
    fn spatial(self) -> bool {
        matches!(self.property, MotionProperty::TranslationX | MotionProperty::TranslationY
            | MotionProperty::TranslationZ | MotionProperty::Elevation | MotionProperty::PivotX | MotionProperty::PivotY)
    }

    fn offset_with_keys(self, keys: &[MotionCycleKey], units: Option<&[MotionOffsetUnit]>, index: usize, density: f32, font_scale: f32) -> f32 {
        let value = keys[index].offset;
        let Some(units) = units else { return value };
        let unit = units.get(index).copied().unwrap_or(MotionOffsetUnit::Number);
        let pixels = match unit {
            MotionOffsetUnit::Number | MotionOffsetUnit::Px => value,
            MotionOffsetUnit::Dp => value * density,
            MotionOffsetUnit::Sp => value * density * font_scale,
        };
        if self.spatial() {
            pixels / density
        } else {
            pixels
        }
    }

    #[cfg(test)]
    fn offset_envelope(self, progress: f32, density: f32, font_scale: f32) -> f32 {
        let units = match self.wave { MotionWave::WithOffsetUnits(_, units) => Some(units), _ => None };
        self.offset_envelope_with_keys(self.keys, units, self.linear, progress, density, font_scale)
    }

    fn offset_envelope_with_keys(self, keys: &[MotionCycleKey], units: Option<&[MotionOffsetUnit]>, linear: bool, progress: f32, density: f32, font_scale: f32) -> f32 {
        if keys.is_empty() { return 0.0; }
        if keys.len() == 1 { return self.offset_with_keys(keys, units, 0, density, font_scale); }
        sample_custom_curve(keys.len(), |index| (keys[index].progress, self.offset_with_keys(keys, units, index, density, font_scale)),
            linear, progress)
    }

    fn envelope_with_keys(self, keys: &[MotionCycleKey], linear: bool, progress: f32, field: impl Fn(&MotionCycleKey) -> f32) -> f32 {
        let Some(first) = keys.first() else {
            return 0.0;
        };
        if keys.len() == 1 {
            return field(first);
        }
        sample_custom_curve(
            keys.len(),
            |i| (keys[i].progress, field(&keys[i])),
            linear,
            progress,
        )
    }

    fn sample(self, progress: f32, density: f32, font_scale: f32) -> f32 {
        let units = match self.wave { MotionWave::WithOffsetUnits(_, units) => Some(units), _ => None };
        self.sample_with_keys(self.keys, units, self.wave, self.linear, progress, density, font_scale)
    }

    fn sample_with_keys(self, keys: &[MotionCycleKey], units: Option<&[MotionOffsetUnit]>, wave: MotionWave, _linear: bool, progress: f32, density: f32, font_scale: f32) -> f32 {
        let Some(first) = keys.first() else {
            return 0.0;
        };
        let last = keys.last().unwrap();
        let mut positions = Vec::<f64>::with_capacity(keys.len() + 2);
        let mut periods = Vec::<f32>::with_capacity(keys.len() + 2);
        let binary_search = |values: &[f64], value: f64| {
            let (mut low, mut high) = (0, values.len());
            while low < high {
                let middle = (low + high) / 2;
                if values[middle] < value { low = middle + 1; }
                else if values[middle] > value { high = middle; }
                else { return Ok(middle); }
            }
            Err(low)
        };
        let mut add_point = |position: f64, period: f32| {
            let index = binary_search(&positions, position).unwrap_or_else(|index| index);
            positions.insert(index, position);
            // Pinned Oscillator.addPoint shifts positions but not the period
            // array. Preserve that behavior when inserting before an endpoint.
            periods.push(0.0);
            periods[index] = period;
        };
        if first.progress > 0.0 { add_point(0.0, first.period); }
        if last.progress < 1.0 { add_point(1.0, last.period); }
        for key in keys {
            // XML frame positions are integers and AndroidX divides by 100.0
            // in double precision before comparing against float progress.
            let frame = (key.progress * 100.0).round();
            let position = if key.progress == frame / 100.0 {
                f64::from(frame) / 100.0
            } else {
                f64::from(key.progress)
            };
            add_point(position, key.period);
        }
        let total: f64 = periods.iter().map(|&period| f64::from(period)).sum();
        let area: f64 = (1..periods.len()).map(|index| {
            let height = (periods[index - 1] + periods[index]) / 2.0;
            (positions[index] - positions[index - 1]) * f64::from(height)
        }).sum();
        let scale = (total / area) as f32;
        for period in &mut periods { *period *= scale; }
        let t = f64::from(progress.clamp(0.0, 1.0));
        let turns = match binary_search(&positions, t) {
            Ok(0) => 0.0,
            Ok(_) => 1.0,
            Err(index) if index > 0 && index < positions.len() => {
                let area_before: f64 = (1..index).map(|i| {
                    let height = (periods[i - 1] + periods[i]) / 2.0;
                    (positions[i] - positions[i - 1]) * f64::from(height)
                }).sum();
                let left = positions[index - 1];
                let slope = f64::from(periods[index] - periods[index - 1]) / (positions[index] - left);
                area_before + (f64::from(periods[index - 1]) - slope * left) * (t - left)
                    + slope * (t * t - left * left) / 2.0
            }
            Err(_) => 0.0,
        };
        let envelope = |field: &dyn Fn(usize) -> f32| {
            if keys.len() == 1 { f64::from(field(0)) }
            else { sample_custom_curve_double(keys.len(), |index| (keys[index].progress, field(index)), false, progress) }
        };
        (envelope(&|index| self.offset_with_keys(keys, units, index, density, font_scale))
            + envelope(&|index| {
                let key = &keys[index];
                let amplitude = if self.spatial() { key.amplitude.dimension_dp(density, font_scale) } else { key.amplitude };
                amplitude.channels()[0]
            })
                * wave.sample_cycle(envelope(&|index| keys[index].phase), turns)) as f32
    }
}

#[derive(Clone, Default)]
pub(super) struct MotionTimePhase {
    phase: f64,
    last_frame: Option<f64>,
    running: bool,
}

impl MotionTimePhase {
    fn sample(
        &mut self,
        track: MotionCycleTrack,
        progress: f32,
        frame: &mut Frame<'_>,
        density: f32,
        font_scale: f32,
    ) -> MotionCustomValue {
        let units = match track.wave { MotionWave::WithOffsetUnits(_, units) => Some(units), _ => None };
        self.sample_with_keys(track, track.keys, units, track.wave, track.linear, progress, frame, density, font_scale)
    }

    fn sample_with_keys(
        &mut self, track: MotionCycleTrack, keys: &[MotionCycleKey], units: Option<&[MotionOffsetUnit]>, wave: MotionWave,
        linear: bool, progress: f32, frame: &mut Frame<'_>, density: f32, font_scale: f32,
    ) -> MotionCustomValue {
        let now = frame.time();
        self.running = false;
        // AndroidX's native time splines receive their setup timestamp;
        // CustomSet is constructed without one and starts at time zero.
        let custom = matches!(track.property, MotionProperty::Custom(_));
        let previous = self.last_frame.replace(now).unwrap_or(if custom { 0.0 } else { now });
        let frequency = track.envelope_with_keys(keys, linear, progress, |key| key.period);
        let offset = track.offset_envelope_with_keys(keys, units, linear, progress, density, font_scale);
        let Some(first) = keys.first() else {
            return MotionCustomValue::Float(offset);
        };
        if frequency == 0.0 && !custom {
            return MotionCustomValue::Float(offset);
        }
        if frequency != 0.0 && !frame.reduced_motion() {
            self.phase = (self.phase + (now - previous).max(0.0) * f64::from(frequency)) % 1.0;
            self.running = true;
            frame.wake_at(now + 1.0 / 60.0);
        }
        let phase = self.phase as f32;
        let wave_kind = match wave { MotionWave::WithOffsetUnits(wave, _) => *wave, wave => wave };
        let wave = match wave_kind {
            MotionWave::Square => {
                if phase == 0.0 {
                    0.0
                } else {
                    phase.signum()
                }
            }
            MotionWave::Triangle => 1.0 - phase.abs(),
            MotionWave::Custom(_) => MotionWave::Sin.sample(0.0, phase),
            wave => wave.sample(0.0, phase),
        };
        let color = matches!(
            first.amplitude,
            MotionCustomValue::Color(_) | MotionCustomValue::ColorDrawable(_)
        );
        let dimension = custom && first.amplitude.is_dimension();
        let output_type = if dimension { MotionCustomValue::DimensionPx(0.0) }
            else if track.spatial() && first.amplitude.is_dimension() { MotionCustomValue::Float(0.0) }
            else { first.amplitude };
        let amplitude = |channel| track.envelope_with_keys(keys, linear, progress, |key| {
            let value = if dimension || track.spatial() { key.amplitude.dimension_dp(density, font_scale) } else { key.amplitude };
            value.channels()[channel] * if dimension { density } else { 1.0 }
        });
        let channels = if color { 4 } else { 1 };
        if custom && !frame.reduced_motion() && (0..channels).any(|channel| amplitude(channel) != 0.0) {
            self.running = true;
            frame.wake_at(now + 1.0 / 60.0);
        }
        output_type
            .from_channels(std::array::from_fn(|channel| {
                if channel > 0 && !color {
                    return 0.0;
                }
                offset + amplitude(channel) * wave
            }))
    }
}

fn sample_extended_spline_double(values: &[f32], progress: f64) -> f64 {
    if values.len() < 2 { return progress; }
    let last = values.len() - 1;
    let gap = 1.0 / last as f64;
    let point = |i: usize| {
        if i < last {
            (i as f64 * gap - 1.0, f64::from(values[i + 1]) - 1.0 - gap)
        } else if i <= 2 * last {
            ((i - last) as f64 * gap, f64::from(values[i - last]))
        } else {
            ((i - 2 * last) as f64 * gap + 1.0, f64::from(values[i - 2 * last]) + 1.0)
        }
    };
    let count = 3 * last + 1;
    let slope = |i: usize| { let (x0, y0) = point(i); let (x1, y1) = point(i + 1); (y1 - y0) / (x1 - x0) };
    let mut tangents: Vec<f64> = (0..count).map(|i| match i {
        0 => slope(0), i if i == count - 1 => slope(i - 1), i => (slope(i - 1) + slope(i)) * 0.5,
    }).collect();
    for i in 0..count - 1 {
        let s = slope(i);
        if s == 0.0 { tangents[i] = 0.0; tangents[i + 1] = 0.0; }
        else {
            let a = tangents[i] / s;
            let b = tangents[i + 1] / s;
            let h = a.hypot(b);
            if h > 9.0 { tangents[i] = 3.0 / h * a * s; tangents[i + 1] = 3.0 / h * b * s; }
        }
    }
    let (first_x, first_y) = point(0);
    if progress <= first_x { return first_y + (progress - first_x) * tangents[0]; }
    let (last_x, last_y) = point(count - 1);
    if progress >= last_x { return last_y + (progress - last_x) * tangents[count - 1]; }
    let i = (1..count - 1).take_while(|&i| point(i).0 <= progress).count();
    let (x0, y0) = point(i);
    let (x1, y1) = point(i + 1);
    let dx = x1 - x0;
    let u = (progress - x0) / dx;
    let u2 = u * u;
    let u3 = u2 * u;
    (2.0 * u3 - 3.0 * u2 + 1.0) * y0 + (u3 - 2.0 * u2 + u) * dx * tangents[i]
        + (-2.0 * u3 + 3.0 * u2) * y1 + (u3 - u2) * dx * tangents[i + 1]
}

fn sample_extended_spline(values: &[f32], progress: f32) -> f32 {
    if values.len() < 2 {
        return progress;
    }
    // Extend the samples on both sides so the endpoint tangents
    // follow AndroidX's extended wave knots.
    let last = values.len() - 1;
    let gap = 1.0 / last as f32;
    let point = |i: usize| {
        if i < last {
            (i as f32 * gap - 1.0, values[i + 1] - 1.0 - gap)
        } else if i <= 2 * last {
            ((i - last) as f32 * gap, values[i - last])
        } else {
            (
                (i - 2 * last) as f32 * gap + 1.0,
                values[i - 2 * last] + 1.0,
            )
        }
    };
    sample_curve(3 * last + 1, point, false, progress)
}

fn sample_curve(count: usize, point: impl Fn(usize) -> (f32, f32), linear: bool, t: f32) -> f32 {
    if linear {
        let (first_x, first_y) = point(0);
        let (last_x, last_y) = point(count - 1);
        if t <= first_x {
            let (next_x, next_y) = point(1);
            return first_y + (t - first_x) * ((next_y - first_y) / (next_x - first_x));
        }
        if t >= last_x {
            let segment = (0..count - 1).find(|&i| last_x <= point(i + 1).0).unwrap_or(count - 2);
            let (x0, y0) = point(segment);
            let (x1, y1) = point(segment + 1);
            return last_y + (t - last_x) * ((y1 - y0) / (x1 - x0));
        }
    }
    let index = (1..count - 1)
        .take_while(|&index| point(index).0 <= t)
        .count();
    let (x0, y0) = point(index);
    let (x1, y1) = point(index + 1);
    let u = (t - x0) / (x1 - x0);
    if linear {
        return y0 + (y1 - y0) * u;
    }
    let slope = |index: usize| {
        let (x0, y0) = point(index);
        let (x1, y1) = point(index + 1);
        (y1 - y0) / (x1 - x0)
    };
    let mut tangents: Vec<f32> = (0..count)
        .map(|i| match i {
            0 => slope(0),
            i if i == count - 1 => slope(i - 1),
            i => (slope(i - 1) + slope(i)) * 0.5,
        })
        .collect();
    for i in 0..count - 1 {
        let secant = slope(i);
        if secant == 0.0 {
            tangents[i] = 0.0;
            tangents[i + 1] = 0.0;
        } else {
            let magnitude = (tangents[i] / secant).hypot(tangents[i + 1] / secant);
            if magnitude > 9.0 {
                tangents[i] *= 3.0 / magnitude;
                tangents[i + 1] *= 3.0 / magnitude;
            }
        }
    }
    let (first_x, first_y) = point(0);
    if t <= first_x {
        let slope = if tangents[0].is_finite() && tangents[1].is_finite() && point(1).0 > first_x {
            tangents[0]
        } else { f32::NAN };
        return first_y + (t - first_x) * slope;
    }
    let (last_x, last_y) = point(count - 1);
    if t >= last_x {
        let segment = (0..count - 1).find(|&i| last_x <= point(i + 1).0).unwrap_or(count - 2);
        let slope = if tangents[segment].is_finite() && tangents[segment + 1].is_finite()
            && point(segment + 1).0 > point(segment).0 { tangents[segment + 1] } else { f32::NAN };
        return last_y + (t - last_x) * slope;
    }
    let u2 = u * u;
    let u3 = u2 * u;
    let dx = x1 - x0;
    (2.0 * u3 - 3.0 * u2 + 1.0) * y0
        + (u3 - 2.0 * u2 + u) * dx * tangents[index]
        + (-2.0 * u3 + 3.0 * u2) * y1
        + (u3 - u2) * dx * tangents[index + 1]
}

// Custom ViewSpline's CurveFit stores its points and interpolates in doubles,
// then writes floats for the view setter. Keep that rounding order for colors.
fn sample_custom_curve(count: usize, point: impl Fn(usize) -> (f32, f32), linear: bool, t: f32) -> f32 {
    sample_custom_curve_double(count, point, linear, t) as f32
}

fn sample_custom_curve_double(count: usize, point: impl Fn(usize) -> (f32, f32), linear: bool, t: f32) -> f64 {
    let points: Vec<(f64, f64)> = (0..count).map(|i| {
        let (x, y) = point(i);
        let frame = (x * 100.0).round();
        let x = if x == frame / 100.0 { f64::from(frame) / 100.0 } else { f64::from(x) };
        (x, f64::from(y))
    }).collect();
    let t = f64::from(t);
    let slopes: Vec<_> = points.windows(2).map(|pair| (pair[1].1 - pair[0].1) / (pair[1].0 - pair[0].0)).collect();
    if linear {
        if t <= points[0].0 { return points[0].1 + (t - points[0].0) * slopes[0]; }
        if t >= points[count - 1].0 {
            let last = points[count - 1];
            let index = (0..count - 1).find(|&i| last.0 <= points[i + 1].0).unwrap_or(count - 2);
            return last.1 + (t - last.0) * slopes[index];
        }
        let index = (1..count - 1).take_while(|&i| points[i].0 <= t).count();
        let fraction = (t - points[index].0) / (points[index + 1].0 - points[index].0);
        return points[index].1 * (1.0 - fraction) + points[index + 1].1 * fraction;
    }
    let mut tangents: Vec<_> = (0..count).map(|i| if i == 0 { slopes[0] } else if i == count - 1 {
        slopes[i - 1]
    } else { (slopes[i - 1] + slopes[i]) * 0.5 }).collect();
    for i in 0..count - 1 {
        if slopes[i] == 0.0 { tangents[i] = 0.0; tangents[i + 1] = 0.0; }
        else {
            let magnitude = (tangents[i] / slopes[i]).hypot(tangents[i + 1] / slopes[i]);
            if magnitude > 9.0 { tangents[i] *= 3.0 / magnitude; tangents[i + 1] *= 3.0 / magnitude; }
        }
    }
    let endpoint_slope = |endpoint: f64| {
        let index = (0..count - 1).find(|&i| endpoint <= points[i + 1].0).unwrap_or(count - 2);
        let (x0, y0) = points[index]; let (x1, y1) = points[index + 1];
        let h = x1 - x0; let x = (endpoint - x0) / h; let x2 = x * x;
        (-6.0 * x2 * y1 + 6.0 * x * y1 + 6.0 * x2 * y0 - 6.0 * x * y0
            + 3.0 * h * tangents[index + 1] * x2 + 3.0 * h * tangents[index] * x2
            - 2.0 * h * tangents[index + 1] * x - 4.0 * h * tangents[index] * x + h * tangents[index]) / h
    };
    if t <= points[0].0 { return points[0].1 + (t - points[0].0) * endpoint_slope(points[0].0); }
    if t >= points[count - 1].0 { return points[count - 1].1 + (t - points[count - 1].0) * endpoint_slope(points[count - 1].0); }
    let index = (1..count - 1).take_while(|&i| points[i].0 <= t).count();
    let (x0, y0) = points[index]; let (x1, y1) = points[index + 1];
    let dx = x1 - x0; let u = (t - x0) / dx; let u2 = u * u; let u3 = u2 * u;
    (2.0 * u3 - 3.0 * u2 + 1.0) * y0 + (u3 - 2.0 * u2 + u) * dx * tangents[index]
        + (-2.0 * u3 + 3.0 * u2) * y1 + (u3 - u2) * dx * tangents[index + 1]
}

#[derive(Clone, Copy)]
pub enum MotionPositionMode {
    Delta,
    Path,
    Parent,
    Axis,
}

#[derive(Clone, Copy)]
pub struct MotionPositionKey {
    pub time: f32,
    pub mode: MotionPositionMode,
    pub arc: MotionPathArc,
    pub easing: Option<MotionEasing>,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: Option<f32>,
    pub height: Option<f32>,
}

#[derive(Clone, Copy)]
pub struct MotionPositionTrack {
    pub target: &'static str,
    pub start_easing: Option<MotionEasing>,
    pub linear: bool,
    pub keys: &'static [MotionPositionKey],
}

impl MotionPositionKey {
    fn resolve(self, start: Rect, end: Rect, parent: Rect) -> Rect {
        let dw = (end.width - start.width) * self.width.unwrap_or(self.time);
        let dh = (end.height - start.height) * self.height.unwrap_or(self.time);
        // Match MotionPaths' float operation order before pixel truncation.
        let dx = (end.x + end.width / 2.0) - (start.x + start.width / 2.0);
        let dy = (end.y + end.height / 2.0) - (start.y + start.height / 2.0);
        // AndroidX stores waypoint geometry as integer pixels, truncating
        // toward zero before constructing the curve fit.
        let pixel = |value: f32| (value as i32) as f32;
        let width = pixel(start.width + dw);
        let height = pixel(start.height + dh);
        let relative_x = |fraction| start.x + dx * fraction - dw * 0.5;
        let relative_y = |fraction| start.y + dy * fraction - dh * 0.5;
        let x_pixel = |x: f32| parent.x + pixel(x - parent.x);
        let y_pixel = |y: f32| parent.y + pixel(y - parent.y);
        let x = self.x.unwrap_or(self.time);
        let y = self.y.unwrap_or(self.time);
        let (x, y) = match self.mode {
            MotionPositionMode::Delta => (x_pixel(relative_x(x)), y_pixel(relative_y(y))),
            MotionPositionMode::Path => {
                let normal = self.y.unwrap_or(0.0);
                (x_pixel(relative_x(x)) - dy * normal, y_pixel(relative_y(x)) + dx * normal)
            }
            MotionPositionMode::Parent => (
                self.x.map_or_else(
                    || x_pixel(relative_x(self.time)),
                    |x| parent.x + pixel((parent.width - width) * x),
                ),
                self.y.map_or_else(
                    || y_pixel(relative_y(self.time)),
                    |y| parent.y + pixel((parent.height - height) * y),
                ),
            ),
            MotionPositionMode::Axis => (
                x_pixel(start.x.min(end.x) + dx.abs() * x - dw * 0.5),
                y_pixel(start.y.min(end.y) + dy.abs() * y - dh * 0.5),
            ),
        };
        Rect {
            x,
            y,
            width,
            height,
        }
    }
    fn resolve_polar(self, start: Rect, end: Rect) -> Rect {
        let lerp = |a, b, t| a + (b - a) * t;
        let width_fraction = self.width.unwrap_or(self.time);
        let height_fraction = self.height.unwrap_or(self.time);
        let radius = if matches!(self.mode, MotionPositionMode::Parent)
            && let Some(x) = self.x
        {
            x * (end.height - start.height).min(end.width - start.width)
        } else {
            lerp(start.x, end.x, self.x.unwrap_or(self.time))
        };
        let angle = if matches!(self.mode, MotionPositionMode::Parent)
            && let Some(y) = self.y
        {
            y
        } else {
            lerp(start.y, end.y, self.y.unwrap_or(self.time))
        };
        Rect {
            x: radius,
            y: angle,
            width: (lerp(start.width, end.width, width_fraction) as i32) as f32,
            height: (lerp(start.height, end.height, height_fraction) as i32) as f32,
        }
    }
}

impl MotionPositionTrack {
    fn eased_progress(self, t: f32) -> f32 {
        self.eased_progress_with_keys(self.keys, t)
    }

    fn eased_progress_with_keys(self, keys: &[MotionPositionKey], t: f32) -> f32 {
        let mut active = self.start_easing.map(|easing| (0.0, easing));
        let mut end = 1.0;
        for key in keys {
            if let Some(easing) = key.easing {
                if key.time >= t {
                    end = key.time;
                    break;
                }
                active = Some((key.time, easing));
            }
        }
        active.map_or(t, |(start, easing)| {
            let span = end - start;
            let offset = (t - start) / span;
            // AndroidX's cubic easing clamps, while StepCurve and Schlick
            // evaluate their functions outside the current keyframe interval.
            let eased = match easing {
                MotionEasing::Spline(_) | MotionEasing::Schlick(_, _) => easing.sample_curve(offset),
                _ => easing.sample(offset.clamp(0.0, 1.0)),
            };
            start + span * eased
        })
    }

    fn sample(
        self,
        start: Rect,
        end: Rect,
        parent: Rect,
        arc: MotionPathArc,
        relative: bool,
        t: f32,
    ) -> Rect {
        self.sample_with_keys(self.keys, start, end, parent, arc, relative, t)
    }

    fn sample_with_keys(
        self,
        keys: &[MotionPositionKey],
        start: Rect,
        end: Rect,
        parent: Rect,
        arc: MotionPathArc,
        relative: bool,
        t: f32,
    ) -> Rect {
        let mut points = Vec::with_capacity(keys.len() + 2);
        points.push((0.0, start));
        points.extend(keys.iter().map(|key| {
            let bounds = if relative {
                key.resolve_polar(start, end)
            } else {
                key.resolve(start, end, parent)
            };
            (key.time, bounds)
        }));
        points.push((1.0, end));
        let differs = |a: f32, b: f32| {
            if a.is_nan() || b.is_nan() {
                a.is_nan() != b.is_nan()
            } else {
                (a - b).abs() > 0.000001
            }
        };
        let sample = |value: fn(Rect) -> f32| {
            // MotionController only adds a dimension to its spline when adjacent
            // MotionPaths differ. Otherwise setView retains the start dimension.
            if points.windows(2).all(|pair| !differs(value(pair[0].1), value(pair[1].1))) {
                return value(start);
            }
            sample_curve(
                points.len(),
                |i| (points[i].0, value(points[i].1)),
                self.linear,
                t,
            )
        };
        let (x, y) = if matches!(arc, MotionPathArc::Unspecified) {
            // AndroidX couples the x/y spline mask: a change in either axis
            // interpolates both, even when the other axis is constant.
            let position_changes = points.windows(2).any(|pair| {
                differs(pair[0].1.x, pair[1].1.x) || differs(pair[0].1.y, pair[1].1.y)
            });
            if position_changes {
                let coordinate = |value: fn(Rect) -> f32| {
                    sample_curve(points.len(), |i| (points[i].0, value(points[i].1)), self.linear, t)
                };
                (coordinate(|r| r.x), coordinate(|r| r.y))
            } else {
                (start.x, start.y)
            }
        } else {
            let segment = keys.partition_point(|key| key.time < t);
            let (t0, a) = points[segment];
            let (t1, b) = points[segment + 1];
            let mut current = MotionPathArc::StartVertical;
            let mut last_vertical = true;
            for mode in std::iter::once(arc).chain(keys[..segment].iter().map(|key| key.arc)) {
                match mode {
                    MotionPathArc::Unspecified => {}
                    MotionPathArc::StartVertical | MotionPathArc::StartHorizontal => {
                        current = mode;
                        last_vertical = matches!(mode, MotionPathArc::StartVertical);
                    }
                    MotionPathArc::Flip => {
                        last_vertical = !last_vertical;
                        current = if last_vertical {
                            MotionPathArc::StartVertical
                        } else {
                            MotionPathArc::StartHorizontal
                        };
                    }
                    _ => current = mode,
                }
            }
            if t0 == t1 && t < t0 {
                (f32::NAN, f32::NAN)
            } else if t0 == t1 && t > t1 {
                current.zero_duration_extrapolated(a, b, t - t1)
            } else {
                current.position(a, b, (t - t0) / (t1 - t0))
            }
        };
        // MotionPaths.setView ignores NaN spline values and keeps that field
        // from the start path. Duplicate endpoint times can produce NaNs even
        // when a dimension is present in the interpolation mask.
        let retain_start = |value: f32, initial: f32| if value.is_nan() { initial } else { value };
        Rect {
            x: retain_start(x, start.x),
            y: retain_start(y, start.y),
            width: retain_start(sample(|r| r.width), start.width).max(0.0),
            height: retain_start(sample(|r| r.height), start.height).max(0.0),
        }
    }
}

/// The initial tangent of a two-endpoint MotionScene path.
#[derive(Clone, Copy)]
pub enum MotionPathArc {
    Unspecified,
    None,
    StartVertical,
    StartHorizontal,
    Flip,
    Below,
    Above,
}

impl MotionPathArc {
    // ArcCurveFit extrapolates a zero-duration final arc from its end point
    // using the arc's infinite velocity, including IEEE zero-times-infinity.
    fn zero_duration_extrapolated(self, start: Rect, end: Rect, delta: f32) -> (f32, f32) {
        let dx = f64::from(end.x - start.x);
        let dy = f64::from(end.y - start.y);
        if matches!(self, Self::Unspecified | Self::None) || dx.abs() < 0.001 || dy.abs() < 0.001 {
            return (f32::NAN, f32::NAN);
        }
        let vertical = match self {
            Self::StartVertical => true,
            Self::Below => dy > 0.0,
            Self::Above => dy < 0.0,
            _ => false,
        };
        let angle = if vertical { 0.0 } else { std::f64::consts::FRAC_PI_2 };
        let (sin, cos) = angle.sin_cos();
        let a = dx * if vertical { -1.0 } else { 1.0 };
        let b = dy * if vertical { 1.0 } else { -1.0 };
        let center_x = if vertical { f64::from(end.x) } else { f64::from(start.x) };
        let center_y = if vertical { f64::from(start.y) } else { f64::from(end.y) };
        let vx = a * cos;
        let vy = -b * sin;
        let norm = f64::INFINITY / vx.hypot(vy);
        let direction = if vertical { -1.0 } else { 1.0 };
        ((center_x + a * sin + f64::from(delta) * direction * vx * norm) as f32,
         (center_y + b * cos + f64::from(delta) * direction * vy * norm) as f32)
    }

    fn position(self, start: Rect, end: Rect, progress: f32) -> (f32, f32) {
        let dx = f64::from(end.x - start.x);
        let dy = f64::from(end.y - start.y);
        if matches!(self, Self::Unspecified | Self::None) || dx.abs() < 0.001 || dy.abs() < 0.001 {
            return (
                start.x + progress * dx as f32,
                start.y + progress * dy as f32,
            );
        }

        // The first flip is horizontal because AndroidX starts with a vertical prior segment.
        let vertical = match self {
            Self::StartVertical => true,
            Self::Below => dy > 0.0,
            Self::Above => dy < 0.0,
            _ => false,
        };
        let point = |angle: f64| {
            let (sin, cos) = angle.sin_cos();
            if vertical {
                (dx * (1.0 - cos), dy * sin)
            } else {
                (dx * sin, dy * (1.0 - cos))
            }
        };

        // Invert cumulative chord length to keep travel approximately uniform on
        // an ellipse, even when its horizontal and vertical spans differ.
        const SEGMENTS: usize = 90;
        let angle_step = std::f64::consts::FRAC_PI_2 / SEGMENTS as f64;
        let mut distances = [0.0; SEGMENTS + 1];
        let mut prior = (0.0, 0.0);
        for index in 1..=SEGMENTS {
            let next = point(index as f64 * angle_step);
            distances[index] = distances[index - 1] + (next.0 - prior.0).hypot(next.1 - prior.1);
            prior = next;
        }
        let length = distances[SEGMENTS];
        let p = f64::from(progress);
        let (x, y) = if p < 0.0 {
            if vertical {
                (0.0, p * length.copysign(dy))
            } else {
                (p * length.copysign(dx), 0.0)
            }
        } else if p > 1.0 {
            let extra = (p - 1.0) * length;
            if vertical {
                (dx + extra.copysign(dx), dy)
            } else {
                (dx, dy + extra.copysign(dy))
            }
        } else {
            let wanted = p * length;
            let upper = distances
                .partition_point(|distance| *distance < wanted)
                .clamp(1, SEGMENTS);
            let lower = upper - 1;
            let fraction = (wanted - distances[lower]) / (distances[upper] - distances[lower]);
            point((lower as f64 + fraction) * angle_step)
        };
        (start.x + x as f32, start.y + y as f32)
    }
}

/// The MotionScene curve maps normalized timeline progress to layout progress.
#[derive(Clone, Copy)]
pub enum MotionEasing {
    Linear,
    EaseInOut,
    EaseIn,
    EaseOut,
    Anticipate,
    Overshoot,
    Bounce,
    AccelerateFactor(f32),
    DecelerateFactor(f32),
    AnticipateTension(f32),
    OvershootTension(f32),
    AnticipateOvershoot(f32),
    Cycle(f32),
    Cubic([f32; 4]),
    Schlick(f32, f32),
    Spline(&'static [f32]),
    Path(&'static [(f32, f32)]),
}

impl MotionEasing {
    fn valid_runtime(self) -> bool {
        let valid = |value: f32| value.is_finite() && value.abs() <= 1_000_000.0;
        match self {
            Self::Linear | Self::EaseInOut | Self::EaseIn | Self::EaseOut | Self::Anticipate | Self::Overshoot | Self::Bounce => true,
            Self::AccelerateFactor(value) | Self::DecelerateFactor(value) | Self::AnticipateTension(value)
            | Self::OvershootTension(value) | Self::AnticipateOvershoot(value) | Self::Cycle(value) => valid(value),
            Self::Cubic(values) => values.into_iter().all(valid) && (0.0..=1.0).contains(&values[0]) && (0.0..=1.0).contains(&values[2]),
            Self::Schlick(shape, threshold) => valid(shape) && valid(threshold),
            Self::Spline(values) => values.len() >= 2 && values.iter().copied().all(valid),
            Self::Path(points) => points.len() >= 2 && points.first() == Some(&(0.0, 0.0))
                && points.last() == Some(&(1.0, 1.0)) && points.iter().all(|&(x, y)| valid(x) && valid(y))
                && points.windows(2).all(|pair| pair[0].0 <= pair[1].0),
        }
    }
    // MotionScene's interpolator is called directly by setInterpolatedProgress.
    // Android path and cubic interpolators clamp their input; the polynomial
    // interpolators instead evaluate their formula outside the unit interval.
    fn sample_interpolator(self, progress: f32) -> f32 {
        match self {
            Self::Cubic(_) | Self::Path(_) if progress <= 0.0 => 0.0,
            Self::Cubic(_) | Self::Path(_) if progress >= 1.0 => 1.0,
            _ => self.sample_curve(progress),
        }
    }

    fn sample(self, progress: f32) -> f32 {
        if progress <= 0.0 || progress >= 1.0 {
            return progress;
        }
        self.sample_curve(progress)
    }

    fn sample_quantized(self, progress: f32) -> f32 {
        // AndroidX wraps Easing.get directly for string quantizers. StepCurve
        // may have nonzero endpoint values, including at the start of a step.
        if matches!(self, Self::Spline(_) | Self::Schlick(_, _)) {
            return self.sample_curve(progress);
        }
        if progress >= 0.0 {
            return self.sample(progress);
        }
        match self {
            Self::Path(_) | Self::Cubic(_) => 0.0,
            _ => self.sample_curve(progress),
        }
    }

    fn sample_curve(self, progress: f32) -> f32 {
        match self {
            Self::Linear => progress,
            Self::EaseInOut => (1.0 - (std::f32::consts::PI * progress).cos()) * 0.5,
            Self::EaseIn => progress * progress,
            Self::EaseOut => 1.0 - (1.0 - progress).powi(2),
            Self::Anticipate => progress * progress * (3.0 * progress - 2.0),
            Self::Overshoot => {
                let remaining = progress - 1.0;
                1.0 + remaining * remaining * (3.0 * remaining + 2.0)
            }
            Self::Bounce => {
                let t = progress * 1.1226;
                let (center, base) = if t < 0.3535 {
                    (0.0, 0.0)
                } else if t < 0.7408 {
                    (0.54719, 0.7)
                } else if t < 0.9644 {
                    (0.8526, 0.9)
                } else {
                    (1.0435, 0.95)
                };
                8.0 * (t - center).powi(2) + base
            }
            Self::AccelerateFactor(factor) => progress.powf(2.0 * factor),
            Self::DecelerateFactor(factor) => 1.0 - (1.0 - progress).powf(2.0 * factor),
            Self::AnticipateTension(tension) => {
                progress * progress * ((tension + 1.0) * progress - tension)
            }
            Self::OvershootTension(tension) => {
                let t = progress - 1.0;
                1.0 + t * t * ((tension + 1.0) * t + tension)
            }
            Self::AnticipateOvershoot(tension) => {
                if progress < 0.5 {
                    let t = 2.0 * progress;
                    0.5 * t * t * ((tension + 1.0) * t - tension)
                } else {
                    let t = 2.0 * progress - 2.0;
                    1.0 + 0.5 * t * t * ((tension + 1.0) * t + tension)
                }
            }
            Self::Cycle(cycles) => (std::f32::consts::TAU * cycles * progress).sin(),
            Self::Spline(values) => sample_extended_spline(values, progress),
            Self::Path(points) => {
                let index = points.partition_point(|&(x, _)| x <= progress);
                let (Some(&(a, y0)), Some(&(b, y1))) = (
                    index.checked_sub(1).and_then(|i| points.get(i)),
                    points.get(index),
                ) else {
                    return progress;
                };
                y0 + (y1 - y0) * (progress - a) / (b - a)
            }
            Self::Schlick(shape, threshold) => {
                let distance = progress - threshold;
                if distance < 0.0 {
                    threshold * progress / (progress - shape * distance)
                } else {
                    (1.0 - threshold) * (progress - 1.0) / (1.0 - progress + shape * distance)
                }
            }
            Self::Cubic([x1, y1, x2, y2]) => {
                let axis = |t: f32, a, b| {
                    let u = 1.0 - t;
                    3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
                };
                let (mut low, mut high) = (0.0, 1.0);
                for _ in 0..20 {
                    let middle = (low + high) * 0.5;
                    if axis(middle, x1, x2) < progress {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                axis((low + high) * 0.5, y1, y2)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct MotionClick {
    pub target: &'static str,
    pub action: MotionClickAction,
}

#[derive(Clone, Copy)]
pub enum MotionClickAction {
    Toggle,
    JumpToggle,
    AnimateEndJumpStart,
    JumpEndAnimateStart,
    AnimateToStart,
    AnimateToEnd,
    JumpToStart,
    JumpToEnd,
}

impl MotionClickAction {
    fn supports_direction(self, toward_end: bool) -> bool {
        match self {
            Self::JumpToStart | Self::AnimateToStart => !toward_end,
            Self::JumpToEnd | Self::AnimateToEnd => toward_end,
            _ => true,
        }
    }
}

#[derive(Clone, Copy)]
pub enum MotionAutoTransition {
    None,
    AnimateToStart,
    AnimateToEnd,
    JumpToStart,
    JumpToEnd,
}

impl MotionAutoTransition {
    fn at_endpoint(self, progress: f32) -> Option<(f32, bool)> {
        match self {
            Self::AnimateToStart if progress == 1.0 => Some((0.0, false)),
            Self::AnimateToEnd if progress == 0.0 => Some((1.0, false)),
            Self::JumpToStart if progress == 1.0 => Some((0.0, true)),
            Self::JumpToEnd if progress == 0.0 => Some((1.0, true)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionTransitionEventKind {
    Started,
    Changed { progress: f32 },
    Completed { state: &'static str },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionTransitionEvent {
    pub scene: &'static str,
    pub transition: &'static str,
    pub start_state: &'static str,
    pub end_state: &'static str,
    pub kind: MotionTransitionEventKind,
}

#[derive(Clone, Copy, Default)]
pub(super) struct MotionPlayback {
    completed_temporary_duration: Option<f64>,
    last_sample: Option<(f64, f32)>,
    sample_velocity: f32,
    progress: f32,
    progress_is_interpolated: bool,
    last_progress_interpolator: Option<MotionEasing>,
    target: Option<f32>,
    reported_target: Option<f32>,
    retained_display_progress: Option<f32>,
    scene_time_cycles_running: bool,
    transition_duration_override: Option<f64>,
    last_tick: Option<f64>,
    auto_disabled: bool,
    auto_touch: bool,
    interaction_disabled: bool,
    instant_auto_hops: usize,
    listener_progress: f32,
    listener_started: bool,
    click_listener_state: Option<&'static str>,
    schedule_ready: bool,
    drag: Option<MotionDrag>,
    release_profile: Option<MotionReleaseProfile>,
    retained_touch_profile: Option<MotionReleaseProfile>,
    retained_spring_target: Option<f32>,
    stoplogic_stage3_end: f32,
    release_interpolator_velocity: Option<f32>,
    touch_interpolator_active: bool,
    spring_velocity: f32,
    nested_scroll: Option<(f64, f32)>,
    responsive_start: Option<&'static Node>,
    responsive_slots: (usize, usize),
    responsive_slot_override: Option<(bool, usize)>,
}

impl LayoutState {
    /// Register the generated scene for a MotionLayout's XML ID.
    pub fn install_motion_scene(&mut self, id: &'static str, scene: MotionScene) {
        self.motion_trigger_history.retain(|(owner, _, _), _| *owner != id);
        self.motion_trigger_edge_groups.retain(|(owner, _), _| *owner != id);
        self.motion_trigger_key_groups.retain(|(owner, _, _, _), _| *owner != id);
        self.motion_trigger_key_order.retain(|(owner, _, _, _), _| *owner != id);
        self.motion_trigger_key_identity.retain(|(owner, _, _, _), _| *owner != id);
        self.motion_trigger_key_patterns.retain(|(owner, _, _, _), _| *owner != id);
        self.motion_trigger_pattern_matches.retain(|(owner, _), _| *owner != id);
        self.motion_trigger_patterns_dirty.remove(id);
        self.motion_position_key_patterns.retain(|(owner, _, _, _, _), _| *owner != id);
        self.motion_position_key_fits.retain(|(owner, _, _, _, _), _| *owner != id);
        self.motion_position_selected_keys.retain(|(owner, _), _| *owner != id);
        self.motion_position_selected_fits.retain(|(owner, _), _| *owner != id);
        self.motion_position_patterns_dirty.remove(id);
        self.motion_property_key_candidates.retain(|(owner, _, _, _, _), _| *owner != id);
        self.motion_property_selected_keys.retain(|(owner, _, _), _| *owner != id);
        self.motion_custom_key_candidates.retain(|(owner, _, _, _, _), _| *owner != id);
        self.motion_custom_selected_keys.retain(|(owner, _, _), _| *owner != id);
        self.motion_cycle_key_candidates.retain(|(owner, _, _, _, _), _| *owner != id);
        self.motion_cycle_selected_keys.retain(|(owner, _, _), _| *owner != id);
        self.motion_time_cycle_key_candidates.retain(|(owner, _, _, _, _), _| *owner != id);
        self.motion_time_cycle_selected_keys.retain(|(owner, _, _), _| *owner != id);
        self.motion_trigger_identity_history.retain(|(owner, _, _), _| *owner != id);
        self.install_motion_scene_inner(id, scene);
    }

    fn install_motion_scene_inner(&mut self, id: &'static str, scene: MotionScene) {
        self.motion_finished_independent.retain(|(scene, _), _| *scene != id);
        self.motion_position_patterns_dirty.insert(id);
        self.motion_layout_derivatives.retain(|(scene, _), _| *scene != id);
        self.motion_rendered_poses.retain(|(scene, _), _| *scene != id);
        self.motion_dynamic_starts.remove(id);
        self.motion_descendant_bounds.retain(|(scene, _), _| *scene != id);
        self.motion_nested_gesture_owner.remove(id);
        self.motion_declined_touch.remove(id);
        self.motion_collision_bounds.retain(|(scene, _), _| *scene != id);
        self.motion_anonymous_bounds.retain(|(scene, _), _| *scene != id);
        self.motion_descendant_clips.retain(|(scene, _), _| *scene != id);
        self.motion_descendant_transforms.retain(|(scene, _), _| *scene != id);
        self.motion_descendant_roots.remove(id);
        self.motion_descendant_signatures.remove(id);
        self.motion_descendant_scroll_limits.retain(|(scene, _), _| *scene != id);
        self.motion_set_animations.remove(id);
        self.motion_finished_temporary.remove(id);
        self.motion_custom_values
            .retain(|(scene, _, _), _| *scene != id);
        self.motion_animated_view_progress.retain(|(scene, _), _| *scene != id);
        self.motion_scenes.insert(id, scene);
        let playback = self.motion_playback.entry(id).or_default();
        playback.reported_target = None;
        playback.touch_interpolator_active = false;
        playback.completed_temporary_duration = None;
        playback.click_listener_state = None;
        playback.last_sample = None;
        playback.sample_velocity = 0.0;
        playback.progress_is_interpolated = false;
        playback.drag = None;
        playback.responsive_start = None;
        playback.responsive_slots = (0, 0);
        playback.responsive_slot_override = None;
        playback.nested_scroll = None;
        for ((scene, _, _), phase) in &mut self.motion_time_phases {
            if *scene == id {
                phase.last_frame = None;
            }
        }
        self.motion_trigger_states
            .retain(|(scene, _), _| *scene != id);
    }

    /// Install a scene graph in XML order, with its first transition active.
    pub fn install_motion_transitions(
        &mut self,
        id: &'static str,
        transitions: &'static [MotionTransition],
    ) {
        self.synchronize_motion_shared_values();
        if let Some(first) = transitions.first() {
            self.set_motion_shared_scene_keys(id, &[]);
            self.motion_layout_policies.retain(|(owner, _), _| *owner != id);
            self.motion_spring_configs.retain(|(owner, _), _| *owner != id);
            self.motion_layout_bounds_cache.remove(id);
            self.motion_wrap_available.borrow_mut().retain(|(owner, _), _| *owner != id);
            self.motion_root_viewports.remove(id);
            self.motion_root_parent_origins.remove(id);
            self.motion_intercept_touch_flags.retain(|(owner, _)| *owner != id);
            self.motion_view_transitions.remove(id);
            self.motion_view_key_triggers.retain(|(scene, _), _| *scene != id);
            self.motion_shared_listener_values.retain(|(owner, _), _| *owner != id);
            self.motion_view_key_units.retain(|(owner, _, _, _), _| *owner != id);
            self.motion_set_progress_values.retain(|(owner, _), _| *owner != id);
            self.motion_abstract_clicks.retain(|(scene, _), _| *scene != id);
            self.motion_abstract_click_templates.retain(|(scene, _), _| *scene != id);
            self.motion_inserted_edge_templates.retain(|(scene, _), _| *scene != id);
            self.motion_variant_units.retain(|(scene, _), _| *scene != id);
            self.motion_view_enabled
                .retain(|(scene, _), _| *scene != id);
            self.motion_view_patterns.retain(|(scene, _), _| *scene != id);
            self.motion_constraint_tags.retain(|(scene, _), _| *scene != id);
            self.motion_set_tags.retain(|(scene, _), _| *scene != id);
            self.motion_set_pivot_targets.retain(|(scene, _), _| *scene != id);
            self.motion_set_path_rotations.retain(|(scene, _), _| *scene != id);
            self.motion_runtime_set_pivots.retain(|(scene, _), _| *scene != id);
            self.motion_runtime_set_visibility_modes.retain(|(scene, _), _| *scene != id);
            self.motion_set_visibility_modes.retain(|(scene, _), _| *scene != id);
            self.motion_view_pivot_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_all_set_pivot_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_runtime_set_tags.retain(|(scene, _), _| *scene != id);
            self.motion_set_custom.retain(|(scene, _), _| *scene != id);
            self.motion_runtime_set_custom.retain(|(scene, _), _| *scene != id);
            self.motion_runtime_set_native.retain(|(scene, _), _| *scene != id);
            self.motion_runtime_set_biases.retain(|(scene, _), _| *scene != id);
            self.motion_runtime_set_percents.retain(|(scene, _), _| *scene != id);
            self.motion_runtime_set_size_bounds.retain(|(scene, _), _| *scene != id);
            self.motion_view_size_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_all_set_size_deltas.retain(|(scene, _, _), _| *scene != id);
            self.motion_runtime_set_ratios.retain(|(scene, _), _| *scene != id);
            self.motion_view_ratio_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_all_set_ratio_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_view_percent_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_all_set_percent_deltas.retain(|(scene, _, _), _| *scene != id);
            self.motion_view_bias_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_all_set_bias_deltas.retain(|(scene, _, _), _| *scene != id);
            self.motion_view_native_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_all_set_native_deltas.retain(|(scene, _, _), _| *scene != id);
            self.motion_view_custom_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_all_set_custom_deltas.retain(|(scene, _, _), _| *scene != id);
            self.motion_view_constraint_tag_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_all_set_tag_deltas.retain(|(scene, _), _| *scene != id);
            self.motion_responsive_tag_sets.retain(|(scene, _), _| *scene != id);
            self.motion_view_tags.retain(|(scene, _, _)| *scene != id);
            self.motion_independent_views
                .retain(|(scene, _), _| *scene != id);
            self.motion_all_states_deltas.remove(id);
            self.motion_transition_arcs
                .retain(|(scene, _), _| *scene != id);
            self.motion_transition_durations
                .retain(|(scene, _), _| *scene != id);
            self.motion_scene_default_durations.remove(id);
            self.motion_transition_templates.retain(|(owner, _), _| *owner != id);
            self.motion_transition_enabled
                .retain(|(scene, _), _| *scene != id);
            self.motion_runtime_sets
                .retain(|(scene, _), _| *scene != id);
            self.motion_inserted_set_bases.retain(|(scene, _), _| *scene != id);
            self.motion_inserted_set_defaults.retain(|(scene, _), _| *scene != id);
            self.motion_inserted_edge_start_sets.retain(|(scene, _), _| *scene != id);
            self.motion_inserted_edge_source_config.retain(|(scene, _), _| *scene != id);
            self.motion_runtime_set_source_config.retain(|(scene, _), _| *scene != id);
            self.motion_time_phases
                .retain(|(scene, _, _), _| *scene != id);
            self.motion_schedules.remove(id);
            self.motion_declared_transition_indices.remove(id);
            self.motion_playback.entry(id).or_default().schedule_ready = false;
            self.motion_transitions.insert(id, (std::sync::Arc::from(transitions), 0));
            self.install_motion_scene(id, first.scene);
            self.set_motion_progress(id, 0.0);
            self.reset_motion_listener(id, 0.0);
        }
    }

    /// Set MotionScene's default transition duration in milliseconds.
    pub fn set_motion_scene_default_duration(&mut self, scene: &str, milliseconds: i32) -> bool {
        let Some((&id, _)) = self.motion_transitions.get_key_value(scene) else { return false };
        self.motion_scene_default_durations.insert(id, f64::from(milliseconds.max(8)) / 1000.0);
        true
    }

    /// Register an installed edge as a template for lazily generated edges.
    pub fn install_motion_transition_template(&mut self, scene: &str, destination: Option<&'static str>, edge: usize) -> bool {
        let Some((&id, (edges, _))) = self.motion_transitions.get_key_value(scene) else { return false };
        if edge >= edges.len() || destination.is_some_and(|name| self.motion_set_base(id, name).is_none()) { return false; }
        self.motion_transition_templates.insert((id, destination), edge);
        true
    }

    /// Configure layout-request handling for a scene or one transition index.
    pub fn set_motion_layout_policy(&mut self, scene: &str, edge: Option<usize>, policy: MotionLayoutPolicy) -> bool {
        let Some((&id, (edges, _))) = self.motion_transitions.get_key_value(scene) else { return false };
        if edge.is_some_and(|index| index >= edges.len()) { return false; }
        self.motion_layout_policies.insert((id, edge), policy);
        self.motion_layout_bounds_cache.remove(id);
        true
    }

    fn motion_set_base(
        &self,
        scene: &str,
        name: &str,
    ) -> Option<(&'static str, &'static str, &'static Node)> {
        let (id, (edges, active)) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active)))?;
        let current = edges[active];
        if current.start_state == name {
            return Some((id, current.start_state, self.motion_start_node(id)?));
        }
        if current.end_state == name {
            return Some((id, current.end_state, self.motion_scenes.get(id)?.end));
        }
        edges.iter().find_map(|edge| {
            if edge.start_state == name {
                Some((id, edge.start_state, edge.start))
            } else if edge.end_state == name {
                Some((id, edge.end_state, edge.scene.end))
            } else {
                None
            }
        }).or_else(|| self.motion_inserted_set_bases.iter().find_map(|(&(owner, stored_name), &base)|
            (owner == id && stored_name == name).then_some((owner, stored_name, base))))
    }

    /// Return the custom XML value sampled on the most recent render.
    pub fn motion_custom_value(
        &self,
        scene: &str,
        target: &str,
        name: &str,
    ) -> Option<MotionCustomValue> {
        self.motion_custom_values
            .get(&(scene, target, name))
            .copied()
    }

    /// Return the last sampled native `motionProgress` value for a child.
    pub fn motion_animated_view_progress(&self, scene: &str, target: &str) -> Option<f32> {
        self.motion_animated_view_progress.get(&(scene, target)).copied()
    }

    fn edited_motion_children(
        &self,
        scene: &'static str,
        name: &'static str,
        base: &[Node],
    ) -> Option<std::sync::Arc<[Node]>> {
        if let Some(nodes) = self.motion_runtime_sets.get(&(scene, name)) {
            return Some(nodes.clone());
        }
        let deltas = self.motion_all_states_deltas.get(scene)?;
        let mut nodes = base.to_vec();
        for delta in deltas {
            delta.apply(&mut nodes);
        }
        Some(nodes.into())
    }

    fn motion_set_visibility_ignored(&self, scene: &'static str, name: &'static str, child: &'static str) -> bool {
        if let Some(modes) = self.motion_runtime_set_visibility_modes.get(&(scene, name)) {
            return modes.get(child).copied().unwrap_or(false);
        }
        let concrete = self.motion_selected_tag_set(scene, name);
        if let Some(modes) = self.motion_set_visibility_modes.get(&(scene, concrete)) {
            return modes.contains(&child);
        }
        self.motion_transitions.get(scene).and_then(|(edges, _)| edges.iter().find_map(|edge| {
            if self.motion_inserted_set_bases.contains_key(&(scene, edge.start_state))
                || self.motion_inserted_set_bases.contains_key(&(scene, edge.end_state)) { return None; }
            let start = edge.start_state == name;
            if !start && edge.end_state != name { return None; }
            Some(edge.scene.visibility_modes.iter().find(|(target, _, _)| *target == child)
                .is_some_and(|(_, a, b)| if start { *a } else { *b }))
        })).unwrap_or(false)
    }

    /// Register the children with visibilityMode="ignore" for a resolved set.
    pub fn install_motion_constraint_set_visibility_modes(&mut self, scene: &'static str, name: &'static str, ignored: &'static [&'static str]) {
        self.motion_set_visibility_modes.insert((scene, name), ignored);
    }

    fn motion_source_config(&self, scene: &'static str, name: &'static str) -> MotionSourceConfig {
        if let Some(config) = self.motion_runtime_set_source_config.get(&(scene, name)) { return config.clone(); }
        let Some((edges, active)) = self.motion_transitions.get(scene) else { return MotionSourceConfig::default() };
        if edges[*active].start_state == name && !self.motion_inserted_edge_source_config.contains_key(&(scene, *active)) {
            if let Some(&definition) = self.motion_scenes.get(scene) { return MotionSourceConfig::from_scene(definition); }
        }
        edges.iter().find(|edge| edge.start_state == name && !self.motion_inserted_set_bases.contains_key(&(scene, edge.end_state)))
            .map_or_else(MotionSourceConfig::default, |edge| MotionSourceConfig::from_scene(edge.scene))
    }

    /// Clone a named set so it can be edited without changing other scenes.
    pub fn clone_motion_constraint_set(
        &self,
        scene: &str,
        name: &str,
    ) -> Option<MotionConstraintSet> {
        let (id, name, base) = self.motion_set_base(scene, name)?;
        let edited = self.edited_motion_children(id, name, base.children);
        let children = edited.as_deref().unwrap_or(base.children).to_vec();
        let visibility_modes = children.iter().filter_map(|child| self.motion_set_visibility_ignored(id, name, child.id).then_some((child.id, true))).collect();
        Some(MotionConstraintSet {
            original_children: children.clone(),
            children,
            explicit_size_fields: std::collections::HashSet::new(),
            tags: self.motion_runtime_set_tags.get(&(id, name)).cloned().unwrap_or_else(|| {
                let concrete = self.motion_selected_tag_set(id, name);
                let mut tags = self.motion_set_tags.get(&(id, concrete)).map_or_else(HashMap::new, |tags| {
                    tags.iter().map(|&(child, tag)| (child, tag.to_owned())).collect()
                });
                for (&(owner, child), tag) in &self.motion_all_set_tag_deltas {
                    if owner == id { tags.insert(child, tag.clone()); }
                }
                tags
            }),
            custom: self.motion_set_custom_values(id, name),
            native: self.motion_set_native_values(id, name),
            biases: self.motion_set_bias_values(id, name),
            percents: self.motion_set_percent_values(id, name),
            ratios: self.motion_set_ratio_values(id, name),
            size_bounds: self.motion_set_size_values(id, name),
            pivot_targets: self.motion_set_pivot_values(id, name),
            visibility_modes,
            source_config: self.motion_source_config(id, name),
        })
    }

    /// Replace the geometry and animated visual attributes of an existing named set.
    pub fn update_motion_constraint_set(
        &mut self,
        scene: &str,
        name: &str,
        set: MotionConstraintSet,
    ) -> bool {
        self.update_motion_constraint_set_inner(scene, name, set, true)
    }

    /// Register a named runtime snapshot using an existing set's child structure.
    /// Selection and transitions can create an implicit edge for the inserted name.
    pub fn insert_motion_constraint_set(
        &mut self, scene: &str, name: &'static str, base_state: &str, set: MotionConstraintSet,
    ) -> bool {
        if name.is_empty() || self.motion_set_base(scene, name).is_some() { return false; }
        let Some((id, _, base)) = self.motion_set_base(scene, base_state) else { return false };
        self.motion_inserted_set_bases.insert((id, name), base);
        let initial = set.clone();
        if self.update_motion_constraint_set_inner(id, name, set, false) {
            self.motion_inserted_set_defaults.insert((id, name), initial);
            true
        }
        else {
            self.motion_inserted_set_bases.remove(&(id, name));
            false
        }
    }

    fn update_motion_constraint_set_inner(
        &mut self, scene: &str, name: &str, mut set: MotionConstraintSet, apply_tags: bool,
    ) -> bool {
        let Some((id, name, base)) = self.motion_set_base(scene, name) else {
            return false;
        };
        if set.children.len() != base.children.len()
            || set
                .children
                .iter()
                .zip(base.children)
                .any(|(edit, original)| {
                    edit.id != original.id
                        || std::mem::discriminant(&edit.kind)
                            != std::mem::discriminant(&original.kind)
                })
        {
            return false;
        }
        self.motion_layout_bounds_cache.remove(id);
        self.motion_descendant_roots.remove(id);
        // Preserve read-only snapshot access while letting direct Node edits
        // replace previously installed typed dimensions and margins.
        let same_size = |a: Size, b: Size| match (a, b) {
            (Size::Match, Size::Match) | (Size::Wrap, Size::Wrap) => true,
            (Size::Dp(a), Size::Dp(b)) => a == b,
            _ => false,
        };
        for (child, original) in set.children.iter().zip(&set.original_children) {
            let mut changed = Vec::new();
            if !same_size(child.width, original.width) { changed.push(MotionSizeBound::Width); }
            if !same_size(child.height, original.height) { changed.push(MotionSizeBound::Height); }
            for (index, bound) in [MotionSizeBound::MarginLeft, MotionSizeBound::MarginTop,
                MotionSizeBound::MarginRight, MotionSizeBound::MarginBottom].into_iter().enumerate() {
                if child.margin[index] != original.margin[index] { changed.push(bound); }
            }
            for (index, bound) in [MotionSizeBound::MarginStart, MotionSizeBound::MarginEnd].into_iter().enumerate() {
                if child.margin_relative[index] != original.margin_relative[index] { changed.push(bound); }
            }
            for rule in [RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END,
                RULE_CONSTRAINT_END_TO_END, RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_TOP_TO_TOP,
                RULE_CONSTRAINT_TOP_TO_BOTTOM, RULE_CONSTRAINT_BOTTOM_TO_BOTTOM, RULE_CONSTRAINT_BOTTOM_TO_TOP,
                RULE_CONSTRAINT_BASELINE_TO_BASELINE, RULE_CONSTRAINT_BASELINE_TO_TOP, RULE_CONSTRAINT_BASELINE_TO_BOTTOM] {
                let anchor = |node: &Node| node.relative_rules.iter().find(|entry| entry.kind == rule).map(|entry| entry.anchor);
                if anchor(child) != anchor(original) {
                    changed.push(MotionSizeBound::Anchor(rule));
                    if matches!(rule, RULE_CONSTRAINT_START_TO_START | RULE_CONSTRAINT_START_TO_END | RULE_CONSTRAINT_END_TO_END | RULE_CONSTRAINT_END_TO_START) {
                        changed.push(MotionSizeBound::PhysicalAnchor(rule));
                    }
                }
            }
            let circle = |node: &Node| node.relative_rules.iter().find(|entry| entry.kind == RULE_CONSTRAINT_CIRCLE).map(|entry| entry.anchor);
            if circle(child) != circle(original) {
                changed.extend([MotionSizeBound::CircleTarget, MotionSizeBound::CircleRadius, MotionSizeBound::CircleAngle]);
            }
            let baseline_margin = |node: &Node| node.relative_rules.iter().find(|entry| entry.kind == RULE_CONSTRAINT_BASELINE_MARGIN).map(|entry| entry.anchor);
            if baseline_margin(child) != baseline_margin(original) { changed.push(MotionSizeBound::MarginBaseline); }
            for bound in changed {
                if !set.explicit_size_fields.contains(&(child.id, bound)) { set.size_bounds.remove(&(child.id, bound)); }
            }
        }
        self.motion_runtime_set_tags.insert((id, name), set.tags);
        self.motion_runtime_set_custom.insert((id, name), set.custom);
        self.motion_runtime_set_native.insert((id, name), set.native);
        self.motion_runtime_set_biases.insert((id, name), set.biases);
        self.motion_runtime_set_percents.insert((id, name), set.percents);
        self.motion_runtime_set_ratios.insert((id, name), set.ratios);
        self.motion_runtime_set_size_bounds.insert((id, name), set.size_bounds);
        self.motion_runtime_set_pivots.insert((id, name), set.pivot_targets);
        self.motion_runtime_set_visibility_modes.insert((id, name), set.visibility_modes);
        self.motion_runtime_set_source_config.insert((id, name), set.source_config);
        self.refresh_generated_motion_source_config(id, name);
        self.motion_runtime_sets
            .insert((id, name), set.children.into());
        self.refresh_motion_animation_destination(id, name, base);
        if apply_tags && self.motion_current_state(id) == Some(name) {
            self.apply_current_motion_state_tags(id, name);
        }
        true
    }

    fn refresh_generated_motion_source_config(&mut self, scene: &'static str, name: &'static str) {
        let config = self.motion_source_config(scene, name);
        let Some((edges, _)) = self.motion_transitions.get_mut(scene) else { return };
        for (index, edge) in std::sync::Arc::make_mut(edges).iter_mut().enumerate() {
            if edge.start_state == name && self.motion_inserted_edge_source_config.contains_key(&(scene, index)) {
                config.apply(&mut edge.scene);
                self.motion_inserted_edge_source_config.insert((scene, index), config.clone());
            }
        }
    }

    fn motion_stagger_override(&self, scene: &str) -> Option<std::sync::Arc<[Option<f32>]>> {
        let (edges, active) = self.motion_transitions.get(scene)?;
        self.motion_inserted_edge_source_config.get(&(scene, *active))
            .or_else(|| self.motion_runtime_set_source_config.get(&(scene, edges[*active].start_state)))
            .and_then(|config| config.stagger_override.clone())
    }

    fn motion_quantizer_override(&self, scene: &str) -> Option<std::sync::Arc<[MotionQuantizer]>> {
        let (edges, active) = self.motion_transitions.get(scene)?;
        self.motion_inserted_edge_source_config.get(&(scene, *active))
            .or_else(|| self.motion_runtime_set_source_config.get(&(scene, edges[*active].start_state)))
            .and_then(|config| config.quantizer_override.clone())
    }

    fn motion_child_arc_override(&self, scene: &str) -> Option<std::sync::Arc<[(&'static str, MotionPathArc)]>> {
        let (edges, active) = self.motion_transitions.get(scene)?;
        self.motion_inserted_edge_source_config.get(&(scene, *active))
            .or_else(|| self.motion_runtime_set_source_config.get(&(scene, edges[*active].start_state)))
            .and_then(|config| config.child_path_arc_override.clone())
    }

    fn motion_relative_override(&self, scene: &str) -> Option<std::sync::Arc<[(&'static str, &'static str)]>> {
        let (edges, active) = self.motion_transitions.get(scene)?;
        self.motion_inserted_edge_source_config.get(&(scene, *active))
            .or_else(|| self.motion_runtime_set_source_config.get(&(scene, edges[*active].start_state)))
            .and_then(|config| config.relative_override.clone())
    }

    fn refresh_motion_animation_destination(&mut self, id: &'static str, name: &'static str, base: &'static Node) {
        if !self.motion_set_animations.get(id).is_some_and(|animation| animation.destination == name) { return; }
        let children = self.edited_motion_children(id, name, base.children)
            .unwrap_or_else(|| std::sync::Arc::from(base.children));
        let custom = self.motion_set_custom_values(id, name);
        let native = self.motion_set_native_values(id, name);
        let biases = self.motion_set_bias_values(id, name);
        let percents = self.motion_set_percent_values(id, name);
        let ratios = self.motion_set_ratio_values(id, name);
        let size_bounds = self.motion_set_size_values(id, name);
        let animation = self.motion_set_animations.get_mut(id).unwrap();
        animation.new = children;
        animation.new_custom = custom;
        animation.new_native = native;
        animation.new_biases = biases;
        animation.new_percents = percents;
        animation.new_ratios = ratios;
        animation.new_size_bounds = size_bounds;
    }

    /// Update a resting named state and animate from its previous constraint set.
    /// The duration is in seconds.
    pub fn animate_motion_constraint_set(
        &mut self,
        scene: &str,
        name: &str,
        set: MotionConstraintSet,
        duration: f64,
    ) -> bool {
        if !duration.is_finite()
            || self.motion_graph_current_state(scene) != Some(name)
            || self.motion_set_animations.contains_key(scene)
            || self.motion_playback.get(scene).is_some_and(|p| {
                p.target.is_some() || p.drag.is_some() || p.nested_scroll.is_some()
            })
        {
            return false;
        }
        let Some((id, name, base)) = self.motion_set_base(scene, name) else {
            return false;
        };
        let old = self
            .edited_motion_children(id, name, base.children)
            .unwrap_or_else(|| std::sync::Arc::from(base.children));
        let old_custom = self.motion_set_custom_values(id, name);
        let old_native = self.motion_set_native_values(id, name);
        let old_biases = self.motion_set_bias_values(id, name);
        let old_percents = self.motion_set_percent_values(id, name);
        let old_ratios = self.motion_set_ratio_values(id, name);
        let old_size_bounds = self.motion_set_size_values(id, name);
        let old_pivots = self.motion_set_pivot_values(id, name);
        let old_source_config = self.motion_source_config(id, name);
        if !self.update_motion_constraint_set_inner(scene, name, set, false) {
            return false;
        }
        self.motion_finished_temporary.remove(id);
        self.motion_set_animations.insert(
            id,
            MotionSetAnimation {
                destination: name,
                listener_progress: 0.0,
                listener_started: false,
                listener_time: None,
                sample_velocity: 0.0,
                time_phases: HashMap::new(),
                old,
                new: self.motion_runtime_sets[&(id, name)].clone(),
                old_custom,
                new_custom: self.motion_runtime_set_custom[&(id, name)].clone(),
                old_native,
                new_native: self.motion_runtime_set_native[&(id, name)].clone(),
                old_biases,
                new_biases: self.motion_runtime_set_biases[&(id, name)].clone(),
                old_percents,
                new_percents: self.motion_runtime_set_percents[&(id, name)].clone(),
                old_size_bounds,
                new_size_bounds: self.motion_runtime_set_size_bounds[&(id, name)].clone(),
                old_ratios,
                new_ratios: self.motion_runtime_set_ratios[&(id, name)].clone(),
                old_pivots,
                old_source_config,
                easing: MotionEasing::EaseInOut,
                view_transitions: Vec::new(),
                triggers: Vec::new(),
                path_arc: MotionPathArc::Unspecified,
                duration: duration.max(0.008),
                started: None,
            },
        );
        true
    }

    pub fn install_motion_view_transitions(
        &mut self,
        scene: &'static str,
        transitions: &'static [MotionViewTransition],
    ) {
        self.synchronize_motion_shared_values();
        self.motion_shared_listener_values.retain(|(owner, _), _| *owner != scene);
        self.motion_view_enabled
            .retain(|(owner, _), _| *owner != scene);
        self.motion_view_patterns.retain(|(owner, _), _| *owner != scene);
        self.motion_view_key_triggers.retain(|(owner, _), _| *owner != scene);
        self.motion_view_constraint_tag_deltas.retain(|(owner, _), _| *owner != scene);
        self.motion_view_custom_deltas.retain(|(owner, _), _| *owner != scene);
        self.motion_view_native_deltas.retain(|(owner, _), _| *owner != scene);
        self.motion_view_bias_deltas.retain(|(owner, _), _| *owner != scene);
        self.motion_view_percent_deltas.retain(|(owner, _), _| *owner != scene);
        self.motion_view_ratio_deltas.retain(|(owner, _), _| *owner != scene);
        self.motion_view_size_deltas.retain(|(owner, _), _| *owner != scene);
        self.motion_view_pivot_deltas.retain(|(owner, _), _| *owner != scene);
        self.motion_view_key_units.retain(|(owner, _, _, _), _| *owner != scene);
        self.motion_constraint_tags.retain(|(owner, _), _| *owner != scene);
        self.motion_view_transitions.insert(scene, transitions);
        self.set_motion_shared_scene_keys(scene, transitions);
    }

    /// Register trigger keys for a ViewTransition after installing its definition.
    pub fn install_motion_view_key_triggers(&mut self, scene: &'static str, transition: &'static str,
        triggers: &'static [MotionKeyTrigger]) -> bool {
        if !self.motion_view_transitions.get(scene).is_some_and(|entries| entries.iter().any(|entry| entry.id == transition)) {
            return false;
        }
        self.motion_view_key_triggers.insert((scene, transition), triggers);
        true
    }

    /// Preserve the units of native spatial keys in a ViewTransition track.
    pub fn install_motion_view_key_units(&mut self, scene: &'static str, transition: &'static str,
        property: MotionProperty, units: &'static [MotionDimensionUnit]) -> bool {
        self.install_motion_view_target_key_units(scene, transition, "", property, units)
    }

    /// Preserve units for one explicit ViewTransition key target (empty means any target).
    pub fn install_motion_view_target_key_units(&mut self, scene: &'static str, transition: &'static str,
        target: &'static str, property: MotionProperty, units: &'static [MotionDimensionUnit]) -> bool {
        let valid = self.motion_view_transitions.get(scene).is_some_and(|entries| entries.iter().any(|entry| {
            entry.id == transition && entry.keys.iter().any(|track| track.target == target && track.property == property && track.keys.len() == units.len())
        }));
        if valid { self.motion_view_key_units.insert((scene, transition, target, property), units); }
        valid
    }

    /// Register the click target and destination of an abstract MotionScene transition.
    pub fn install_motion_abstract_click(&mut self, scene: &'static str, target: &'static str, destination: &'static str) {
        self.motion_abstract_clicks.insert((scene, target), destination);
        self.motion_abstract_click_templates.remove(&(scene, target));
    }

    /// Associate an abstract click with its own transition template.
    pub fn install_motion_abstract_click_template(&mut self, scene: &'static str, target: &'static str, edge: usize) -> bool {
        if !self.motion_abstract_clicks.contains_key(&(scene, target)) ||
            !self.motion_transitions.get(scene).is_some_and(|(edges, _)| edge < edges.len()) { return false; }
        self.motion_abstract_click_templates.insert((scene, target), edge);
        true
    }

    /// Share key-trigger history between edges instantiated from one abstract transition.
    pub fn install_motion_trigger_edge_group(&mut self, scene: &'static str, edge: usize, representative: usize) {
        if self.motion_transitions.get(scene).is_some_and(|(edges, _)| edge < edges.len() && representative < edges.len()) {
            self.motion_trigger_edge_groups.insert((scene, edge), representative);
        }
    }

    /// Associate expanded pattern targets with their original shared KeyTrigger.
    pub fn install_motion_trigger_key_group(&mut self, scene: &'static str, edge: usize, pair: usize, index: usize, representative: usize) {
        if self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let scene = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            scene.is_some_and(|s| index < s.key_triggers.len() && representative < s.key_triggers.len())
        })) {
            self.motion_trigger_key_groups.insert((scene, edge, pair, index), representative);
        }
    }

    /// Record the KeyFrameSet and target kind used by AndroidX controller setup.
    pub fn install_motion_trigger_key_order(&mut self, scene: &'static str, edge: usize, pair: usize, index: usize, keyset: usize, pattern: bool) {
        if self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let scene = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            scene.is_some_and(|s| index < s.key_triggers.len())
        })) {
            self.motion_trigger_key_order.insert((scene, edge, pair, index), (keyset, pattern));
        }
    }

    /// Identify an XML KeyTrigger consistently across responsive scene pairs.
    pub fn install_motion_trigger_key_identity(&mut self, scene: &'static str, edge: usize, pair: usize, index: usize, identity: usize) {
        if self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let scene = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            scene.is_some_and(|s| index < s.key_triggers.len())
        })) {
            self.motion_trigger_key_identity.insert((scene, edge, pair, index), identity);
        }
    }

    /// Register a KeyTrigger pattern; fallback is the import-time match if the runtime engine rejects it.
    pub fn install_motion_trigger_key_pattern(&mut self, scene: &'static str, edge: usize, pair: usize, index: usize, pattern: &str, fallback: bool) -> bool {
        let valid = self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let scene = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            scene.is_some_and(|s| index < s.key_triggers.len())
        }));
        if !valid { return false; }
        let expression = format!(r"\A(?:{})\z", motion_java_pattern(pattern));
        let compiled = regex::Regex::new(&expression).ok().map(MotionTargetPattern::Fast)
            .or_else(|| fancy_regex::Regex::new(&expression).ok().map(MotionTargetPattern::Advanced))
            .or_else(|| fancy_regex::RegexBuilder::new(&expression).unicode_mode(false).build().ok().map(MotionTargetPattern::Advanced))
            // Some UTF-8 constructs require Unicode mode in fancy-regex;
            // retain support for those with its wider case folding.
            .or_else(|| fancy_regex::Regex::new(&expression.replace("(?i-u", "(?i")).ok().map(MotionTargetPattern::Advanced));
        let supported = compiled.is_some();
        self.motion_trigger_key_patterns.insert((scene, edge, pair, index), (compiled, fallback));
        self.motion_trigger_patterns_dirty.insert(scene);
        supported
    }

    /// Rebuild pattern-based KeyTrigger and KeyPosition targets after changing tags.
    pub fn rebuild_motion_trigger_targets(&mut self, scene: &str) -> bool {
        let Some((&id, _)) = self.motion_scenes.get_key_value(scene) else { return false };
        self.motion_trigger_patterns_dirty.insert(id);
        self.motion_position_patterns_dirty.insert(id);
        true
    }

    /// Rebuild pattern-based keyframe targets after changing constraint tags.
    pub fn rebuild_motion_keyframe_targets(&mut self, scene: &str) -> bool {
        self.rebuild_motion_trigger_targets(scene)
    }

    /// Register a pattern attached to a candidate KeyPosition for an edge.
    pub fn install_motion_position_key_pattern(&mut self, scene: &'static str, edge: usize, pair: usize, track: usize, key: usize, pattern: &str, fallback: bool) -> bool {
        let valid = self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let definition = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            definition.is_some_and(|definition| definition.position_tracks.get(track).is_some_and(|track| key < track.keys.len()))
        }));
        if !valid { return false; }
        let expression = format!(r"\A(?:{})\z", motion_java_pattern(pattern));
        let compiled = regex::Regex::new(&expression).ok().map(MotionTargetPattern::Fast)
            .or_else(|| fancy_regex::Regex::new(&expression).ok().map(MotionTargetPattern::Advanced))
            .or_else(|| fancy_regex::RegexBuilder::new(&expression).unicode_mode(false).build().ok().map(MotionTargetPattern::Advanced))
            .or_else(|| fancy_regex::Regex::new(&expression.replace("(?i-u", "(?i")).ok().map(MotionTargetPattern::Advanced));
        let supported = compiled.is_some();
        self.motion_position_key_patterns.insert((scene, edge, pair, track, key), (compiled, fallback));
        self.motion_position_patterns_dirty.insert(scene);
        supported
    }

    /// Record curve-fit selection order for an authored KeyPosition.
    pub fn install_motion_position_key_fit(&mut self, scene: &'static str, edge: usize, pair: usize, track: usize, key: usize, keyset: usize, pattern: bool, order: usize, linear: bool) -> bool {
        let valid = self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let definition = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            definition.is_some_and(|definition| definition.position_tracks.get(track).is_some_and(|track| key < track.keys.len()))
        }));
        if !valid { return false; }
        self.motion_position_key_fits.insert((scene, edge, pair, track, key), (keyset, pattern, order, linear));
        self.motion_position_patterns_dirty.insert(scene);
        true
    }

    /// Register a KeyAttribute candidate for pattern-based controller setup.
    pub fn install_motion_property_key_candidate(&mut self, scene: &'static str, edge: usize, pair: usize,
        target: &'static str, property: MotionProperty, frame: u8, value: f32, keyset: usize, order: usize,
        fit: Option<bool>, pattern: Option<&str>, fallback: bool) -> bool {
        self.install_motion_property_key_candidate_with_unit(scene, edge, pair, target, property, frame,
            value, MotionDimensionUnit::Dp, keyset, order, fit, pattern, fallback)
    }

    /// Register a KeyAttribute candidate with its authored spatial unit.
    pub fn install_motion_property_key_candidate_with_unit(&mut self, scene: &'static str, edge: usize, pair: usize,
        target: &'static str, property: MotionProperty, frame: u8, value: f32, unit: MotionDimensionUnit,
        keyset: usize, order: usize, fit: Option<bool>, pattern: Option<&str>, fallback: bool) -> bool {
        let valid = frame <= 100 && value.is_finite() && self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let definition = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            definition.is_some_and(|definition| definition.property_tracks.iter().any(|track| track.target == target && track.property == property))
        }));
        if !valid { return false; }
        let compiled = pattern.map(|pattern| {
            let expression = format!(r"\A(?:{})\z", motion_java_pattern(pattern));
            let value = regex::Regex::new(&expression).ok().map(MotionTargetPattern::Fast)
                .or_else(|| fancy_regex::Regex::new(&expression).ok().map(MotionTargetPattern::Advanced))
                .or_else(|| fancy_regex::RegexBuilder::new(&expression).unicode_mode(false).build().ok().map(MotionTargetPattern::Advanced))
                .or_else(|| fancy_regex::Regex::new(&expression.replace("(?i-u", "(?i")).ok().map(MotionTargetPattern::Advanced));
            (value, fallback)
        });
        let supported = compiled.as_ref().is_none_or(|(pattern, _)| pattern.is_some());
        self.motion_property_key_candidates.entry((scene, edge, pair, target, property)).or_default()
            .push(MotionPropertyKeyCandidate { frame, value, unit, keyset, order, fit, pattern: compiled });
        self.motion_position_patterns_dirty.insert(scene);
        supported
    }

    /// Register a custom KeyAttribute candidate for pattern-based setup.
    pub fn install_motion_custom_key_candidate(&mut self, scene: &'static str, edge: usize, pair: usize,
        target: &'static str, name: &'static str, frame: u8, value: MotionCustomValue, keyset: usize, order: usize,
        fit: Option<bool>, pattern: Option<&str>, fallback: bool, seed: bool) -> bool {
        let valid = frame <= 100 && self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let definition = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            definition.is_some_and(|definition| definition.custom_tracks.iter().any(|track| track.target == target && track.name == name))
        }));
        if !valid { return false; }
        let compiled = pattern.map(|pattern| {
            let expression = format!(r"\A(?:{})\z", motion_java_pattern(pattern));
            let value = regex::Regex::new(&expression).ok().map(MotionTargetPattern::Fast)
                .or_else(|| fancy_regex::Regex::new(&expression).ok().map(MotionTargetPattern::Advanced))
                .or_else(|| fancy_regex::RegexBuilder::new(&expression).unicode_mode(false).build().ok().map(MotionTargetPattern::Advanced))
                .or_else(|| fancy_regex::Regex::new(&expression.replace("(?i-u", "(?i")).ok().map(MotionTargetPattern::Advanced));
            (value, fallback)
        });
        let supported = compiled.as_ref().is_none_or(|(pattern, _)| pattern.is_some());
        self.motion_custom_key_candidates.entry((scene, edge, pair, target, name)).or_default()
            .push(MotionCustomKeyCandidate { frame, value, keyset, order, fit, pattern: compiled, seed });
        self.motion_position_patterns_dirty.insert(scene);
        supported
    }

    /// Register a progress-driven KeyCycle candidate for tag-based setup.
    pub fn install_motion_cycle_key_candidate(&mut self, scene: &'static str, edge: usize, pair: usize,
        target: &'static str, property: MotionProperty, key: MotionCycleKey, unit: MotionOffsetUnit, wave: MotionWave,
        keyset: usize, order: usize, pattern: Option<&str>, fallback: bool) -> bool {
        let valid = self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let definition = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            definition.is_some_and(|definition| definition.cycles.iter().any(|track| track.target == target && track.property == property))
        }));
        if !valid { return false; }
        let compiled = pattern.map(|pattern| {
            let expression = format!(r"\A(?:{})\z", motion_java_pattern(pattern));
            let value = regex::Regex::new(&expression).ok().map(MotionTargetPattern::Fast)
                .or_else(|| fancy_regex::Regex::new(&expression).ok().map(MotionTargetPattern::Advanced))
                .or_else(|| fancy_regex::RegexBuilder::new(&expression).unicode_mode(false).build().ok().map(MotionTargetPattern::Advanced))
                .or_else(|| fancy_regex::Regex::new(&expression.replace("(?i-u", "(?i")).ok().map(MotionTargetPattern::Advanced));
            (value, fallback)
        });
        let supported = compiled.as_ref().is_none_or(|(pattern, _)| pattern.is_some());
        self.motion_cycle_key_candidates.entry((scene, edge, pair, target, property)).or_default()
            .push(MotionCycleKeyCandidate { key, unit, wave, keyset, order, pattern: compiled });
        self.motion_position_patterns_dirty.insert(scene);
        supported
    }

    /// Register a time-driven KeyTimeCycle candidate for tag-based setup.
    pub fn install_motion_time_cycle_key_candidate(&mut self, scene: &'static str, edge: usize, pair: usize,
        target: &'static str, property: MotionProperty, key: MotionCycleKey, unit: MotionOffsetUnit, wave: MotionWave,
        keyset: usize, order: usize, pattern: Option<&str>, fallback: bool) -> bool {
        let valid = self.motion_transitions.get(scene).is_some_and(|(edges, _)| edges.get(edge).is_some_and(|item| {
            let definition = if pair == 0 { Some(item.scene) } else { item.responsive_pairs.get(pair - 1).map(|p| p.scene) };
            definition.is_some_and(|definition| definition.time_cycles.iter().any(|track| track.target == target && track.property == property))
        }));
        if !valid { return false; }
        let compiled = pattern.map(|pattern| {
            let expression = format!(r"\A(?:{})\z", motion_java_pattern(pattern));
            let value = regex::Regex::new(&expression).ok().map(MotionTargetPattern::Fast)
                .or_else(|| fancy_regex::Regex::new(&expression).ok().map(MotionTargetPattern::Advanced))
                .or_else(|| fancy_regex::RegexBuilder::new(&expression).unicode_mode(false).build().ok().map(MotionTargetPattern::Advanced))
                .or_else(|| fancy_regex::Regex::new(&expression.replace("(?i-u", "(?i")).ok().map(MotionTargetPattern::Advanced));
            (value, fallback)
        });
        let supported = compiled.as_ref().is_none_or(|(pattern, _)| pattern.is_some());
        self.motion_time_cycle_key_candidates.entry((scene, edge, pair, target, property)).or_default()
            .push(MotionCycleKeyCandidate { key, unit, wave, keyset, order, pattern: compiled });
        self.motion_position_patterns_dirty.insert(scene);
        supported
    }

    pub(super) fn refresh_motion_position_patterns(&mut self, scene: &'static str) {
        if !self.motion_position_patterns_dirty.remove(scene) { return; }
        if self.motion_position_key_patterns.keys().any(|(owner, _, _, _, _)| *owner == scene)
            || self.motion_property_key_candidates.keys().any(|(owner, _, _, _, _)| *owner == scene)
            || self.motion_custom_key_candidates.keys().any(|(owner, _, _, _, _)| *owner == scene)
            || self.motion_cycle_key_candidates.keys().any(|(owner, _, _, _, _)| *owner == scene)
            || self.motion_time_cycle_key_candidates.keys().any(|(owner, _, _, _, _)| *owner == scene) {
            self.motion_layout_derivatives.retain(|(owner, _), _| *owner != scene);
            self.motion_descendant_roots.remove(scene);
            self.motion_descendant_signatures.remove(scene);
        }
        self.motion_position_selected_keys.retain(|(owner, _), _| *owner != scene);
        self.motion_position_selected_fits.retain(|(owner, _), _| *owner != scene);
        self.motion_property_selected_keys.retain(|(owner, _, _), _| *owner != scene);
        self.motion_custom_selected_keys.retain(|(owner, _, _), _| *owner != scene);
        self.motion_cycle_selected_keys.retain(|(owner, _, _), _| *owner != scene);
        self.motion_time_cycle_selected_keys.retain(|(owner, _, _), _| *owner != scene);
        let Some((edges, active)) = self.motion_transitions.get(scene).cloned() else { return };
        let Some(&definition) = self.motion_scenes.get(scene) else { return };
        let slots = self.motion_playback.get(scene).map_or((0, 0), |p| p.responsive_slots);
        let pair = slots.0 * (1 + edges[active].end_variants.len()) + slots.1;
        for (track_index, track) in definition.position_tracks.iter().enumerate() {
            let mut selected = Vec::new();
            let mut has_pattern = false;
            let mut has_fit_metadata = false;
            let mut selected_fit = None;
            for (key_index, &key) in track.keys.iter().enumerate() {
                let fit = self.motion_position_key_fits.get(&(scene, active, pair, track_index, key_index));
                has_fit_metadata |= fit.is_some();
                let keep = if let Some((pattern, fallback)) = self.motion_position_key_patterns.get(&(scene, active, pair, track_index, key_index)) {
                    has_pattern = true;
                    pattern.as_ref().map_or(*fallback, |pattern|
                        self.motion_constraint_tags.get(&(scene, track.target)).is_some_and(|tag| pattern.is_match(tag)))
                } else { true };
                if keep {
                    selected.push(key);
                    if let Some(&(keyset, pattern, order, linear)) = fit {
                        let rank = (keyset, pattern, order);
                        if selected_fit.is_none_or(|(previous, _)| rank > previous) { selected_fit = Some((rank, linear)); }
                    }
                }
            }
            if has_pattern {
                self.motion_position_selected_keys.insert((scene, track.target), selected);
                self.motion_position_selected_fits.insert((scene, track.target), selected_fit.map_or(if has_fit_metadata { false } else { track.linear }, |(_, linear)| linear));
            }
        }
        for (&(owner, edge, slot, target, property), candidates) in &self.motion_property_key_candidates {
            if owner != scene || edge != active || slot != pair { continue; }
            let tag = self.motion_constraint_tags.get(&(scene, target));
            let selected: Vec<_> = candidates.iter().filter(|key| match &key.pattern {
                None => true,
                Some((pattern, fallback)) => pattern.as_ref().map_or(*fallback, |pattern| tag.is_some_and(|tag| pattern.is_match(tag))),
            }).collect();
            self.motion_property_selected_keys.insert((scene, target, property), motion_native_spline_keys(&selected));
        }
        for (&(owner, edge, slot, target, name), candidates) in &self.motion_custom_key_candidates {
            if owner != scene || edge != active || slot != pair || !candidates.iter().any(|key| key.pattern.is_some()) { continue; }
            let tag = self.motion_constraint_tags.get(&(scene, target));
            let mut selected: Vec<_> = candidates.iter().filter(|key| match &key.pattern {
                None => true,
                Some((pattern, fallback)) => pattern.as_ref().map_or(*fallback, |pattern| tag.is_some_and(|tag| pattern.is_match(tag))),
            }).collect();
            selected.sort_by_key(|key| (key.keyset, key.pattern.is_some(), key.order));
            let linear = selected.iter().filter(|key| !key.seed).filter_map(|key| key.fit).last().unwrap_or(false);
            let mut keys = std::collections::BTreeMap::new();
            if selected.iter().any(|key| !key.seed) {
                for key in selected.iter().filter(|key| key.seed) { keys.insert(key.frame, key.value); }
                for key in selected.iter().filter(|key| !key.seed) { keys.insert(key.frame, key.value); }
            }
            self.motion_custom_selected_keys.insert((scene, target, name), MotionSelectedCustomKeys {
                keys: keys.into_iter().map(|(frame, value)| (f32::from(frame) / 100.0, value)).collect(), linear,
            });
        }
        for (&(owner, edge, slot, target, property), candidates) in &self.motion_cycle_key_candidates {
            if owner != scene || edge != active || slot != pair || !candidates.iter().any(|key| key.pattern.is_some()) { continue; }
            let tag = self.motion_constraint_tags.get(&(scene, target));
            let mut selected: Vec<_> = candidates.iter().filter(|key| match &key.pattern {
                None => true,
                Some((pattern, fallback)) => pattern.as_ref().map_or(*fallback, |pattern| tag.is_some_and(|tag| pattern.is_match(tag))),
            }).collect();
            selected.sort_by_key(|key| (key.keyset, key.pattern.is_some(), key.order));
            let wave = selected.last().map_or(MotionWave::Sin, |key| key.wave);
            selected.sort_by(|a, b| a.key.progress.total_cmp(&b.key.progress));
            self.motion_cycle_selected_keys.insert((scene, target, property), MotionSelectedCycleKeys {
                keys: selected.iter().map(|candidate| candidate.key).collect(),
                units: selected.iter().map(|candidate| candidate.unit).collect(), wave, linear: false,
            });
        }
        for (&(owner, edge, slot, target, property), candidates) in &self.motion_time_cycle_key_candidates {
            if owner != scene || edge != active || slot != pair || !candidates.iter().any(|key| key.pattern.is_some()) { continue; }
            let tag = self.motion_constraint_tags.get(&(scene, target));
            let mut selected: Vec<_> = candidates.iter().filter(|key| match &key.pattern {
                None => true,
                Some((pattern, fallback)) => pattern.as_ref().map_or(*fallback, |pattern| tag.is_some_and(|tag| pattern.is_match(tag))),
            }).collect();
            selected.sort_by_key(|key| (key.keyset, key.pattern.is_some(), key.order));
            let rank = |wave: MotionWave| match wave {
                MotionWave::Sin => 0, MotionWave::Square => 1, MotionWave::Triangle => 2,
                MotionWave::Sawtooth => 3, MotionWave::ReverseSawtooth => 4, MotionWave::Cos => 5,
                MotionWave::Bounce => 6, MotionWave::Custom(_) => 7, MotionWave::WithOffsetUnits(_, _) => 0,
            };
            let custom = matches!(property, MotionProperty::Custom(_));
            let mut wave = MotionWave::Sin;
            for key in &selected {
                if rank(key.wave) > rank(wave) || custom && rank(key.wave) == rank(wave) { wave = key.wave; }
            }
            if custom {
                let mut unique = std::collections::BTreeMap::new();
                for key in selected { unique.insert((key.key.progress * 100.0).round() as u8, key); }
                selected = unique.into_values().collect();
            } else if !selected.is_empty() {
                let mut stack = vec![(0, selected.len() - 1)];
                while let Some((low, high)) = stack.pop() {
                    if low >= high { continue; }
                    let pivot = selected[high].key.progress;
                    let mut next = low;
                    for index in low..high {
                        if selected[index].key.progress <= pivot { selected.swap(index, next); next += 1; }
                    }
                    selected.swap(next, high);
                    if next > low { stack.push((low, next - 1)); }
                    if next < high { stack.push((next + 1, high)); }
                }
                selected.dedup_by(|a, b| a.key.progress == b.key.progress);
            }
            let linear = match property {
                MotionProperty::Custom(name) => self.motion_custom_selected_keys.get(&(scene, target, name))
                    .map(|selected| selected.linear).or_else(|| definition.custom_tracks.iter().find(|track| track.target == target && track.name == name).map(|track| track.linear)).unwrap_or(false),
                _ => self.motion_property_selected_keys.get(&(scene, target, property))
                    .map(|selected| selected.linear).or_else(|| definition.property_tracks.iter().find(|track| track.target == target && track.property == property).map(|track| track.linear)).unwrap_or(false),
            };
            if let Some(phase) = self.motion_time_phases.get_mut(&(scene, target, property)) {
                phase.last_frame = None;
                // ViewTimeCycle caches native phase in KeyCache, while its
                // CustomSet reads that cache without writing its own phase.
                if custom { phase.phase = 0.0; }
            }
            self.motion_time_cycle_selected_keys.insert((scene, target, property), MotionSelectedCycleKeys {
                keys: selected.iter().map(|candidate| candidate.key).collect(),
                units: selected.iter().map(|candidate| candidate.unit).collect(), wave, linear,
            });
        }
    }

    fn refresh_motion_trigger_patterns(&mut self, scene: &'static str, definition: MotionScene) {
        if !self.motion_trigger_patterns_dirty.remove(scene) { return; }
        self.motion_trigger_pattern_matches.retain(|(owner, _), _| *owner != scene);
        let Some((edges, active)) = self.motion_transitions.get(scene).cloned() else { return };
        let slots = self.motion_playback.get(scene).map_or((0, 0), |p| p.responsive_slots);
        let pair = slots.0 * (1 + edges[active].end_variants.len()) + slots.1;
        for (index, trigger) in definition.key_triggers.iter().enumerate() {
            if let Some((pattern, fallback)) = self.motion_trigger_key_patterns.get(&(scene, active, pair, index)) {
                let matches = pattern.as_ref().map_or(*fallback, |pattern|
                    self.motion_constraint_tags.get(&(scene, trigger.target)).is_some_and(|tag| pattern.is_match(tag)));
                self.motion_trigger_pattern_matches.insert((scene, index), matches);
            }
        }
    }

    /// Register a full-match constraint-tag pattern for a ViewTransition.
    /// Returns false for an unsupported pattern or unknown transition.
    pub fn set_motion_view_target_pattern(&mut self, scene: &str, transition: &str, pattern: &str) -> bool {
        let Some((&scene, entries)) = self.motion_view_transitions.get_key_value(scene) else { return false };
        let Some(transition) = entries.iter().find(|entry| entry.id == transition).map(|entry| entry.id) else { return false };
        let expression = format!(r"\A(?:{})\z", motion_java_pattern(pattern));
        let pattern = match regex::Regex::new(&expression) {
            Ok(pattern) => MotionTargetPattern::Fast(pattern),
            Err(_) => match fancy_regex::Regex::new(&expression) {
                Ok(pattern) => MotionTargetPattern::Advanced(pattern),
                Err(_) => match fancy_regex::RegexBuilder::new(&expression).unicode_mode(false).build() {
                    Ok(pattern) => MotionTargetPattern::Advanced(pattern),
                    Err(_) => match fancy_regex::Regex::new(&expression.replace("(?i-u", "(?i")) {
                        Ok(pattern) => MotionTargetPattern::Advanced(pattern),
                        Err(_) => return false,
                    },
                },
            },
        };
        self.motion_view_patterns.insert((scene, transition), pattern);
        true
    }

    /// Change a direct child's constraint tag used by ViewTransition patterns.
    pub fn set_motion_constraint_tag(&mut self, scene: &str, child: &str, tag: Option<&str>) -> bool {
        let Some((&scene, _)) = self.motion_scenes.get_key_value(scene) else { return false };
        let Some(child) = self.motion_start_node(scene).and_then(|node| node.children.iter().find(|view| view.id == child)).map(|view| view.id) else { return false };
        if let Some(tag) = tag {
            self.motion_constraint_tags.insert((scene, child), tag.to_owned());
        } else {
            self.motion_constraint_tags.remove(&(scene, child));
        }
        true
    }

    /// Register the resolved non-null constraint tags of an XML ConstraintSet.
    pub fn install_motion_constraint_set_tags(
        &mut self, scene: &'static str, state: &'static str,
        tags: &'static [(&'static str, &'static str)],
    ) {
        self.motion_set_tags.insert((scene, state), tags);
        if self.motion_graph_current_state(scene) == Some(state) {
            self.apply_motion_constraint_set_tags(scene, state);
        }
    }

    /// Register the resolved pivot targets of a named XML ConstraintSet.
    pub fn install_motion_constraint_set_pivot_targets(
        &mut self, scene: &'static str, state: &'static str,
        targets: &'static [(&'static str, &'static str)],
    ) {
        self.motion_set_pivot_targets.insert((scene, state), targets);
    }

    /// Register path-relative rotation offsets for an XML ConstraintSet.
    pub fn install_motion_constraint_set_path_rotations(
        &mut self, scene: &'static str, state: &'static str, values: &'static [(&'static str, f32)],
    ) {
        self.motion_set_path_rotations.insert((scene, state), values);
    }

    /// Register authored `motionProgress` endpoint values for a ConstraintSet.
    pub fn install_motion_constraint_set_progress(
        &mut self, scene: &'static str, state: &'static str, values: &'static [(&'static str, f32)],
    ) {
        self.motion_set_progress_values.insert((scene, state), values);
    }

    /// Register a target delta for a named stateful ViewTransition.
    pub fn install_motion_view_pivot_delta(&mut self, scene: &'static str, transition: &'static str, target: &'static str) {
        self.motion_view_pivot_deltas.insert((scene, transition), target);
    }

    fn motion_set_pivot_values(&self, scene: &'static str, state: &'static str) -> HashMap<&'static str, &'static str> {
        self.motion_runtime_set_pivots.get(&(scene, state)).cloned().unwrap_or_else(|| {
            let concrete = self.motion_selected_tag_set(scene, state);
            let entries = self.motion_set_pivot_targets.get(&(scene, concrete)).copied().or_else(|| {
                let (edges, active) = self.motion_transitions.get(scene)?;
                if edges[*active].start_state == state {
                    self.motion_scenes.get(scene).map(|scene| scene.pivot_targets)
                } else {
                    edges.iter().find(|edge| edge.start_state == state).map(|edge| edge.scene.pivot_targets)
                }
            }).unwrap_or(&[]);
            let mut values: HashMap<_, _> = entries.iter().copied().collect();
            for (&(owner, child), &target) in &self.motion_all_set_pivot_deltas {
                if owner == scene { values.insert(child, target); }
            }
            values
        })
    }

    /// Register resolved custom values from an XML ConstraintSet.
    pub fn install_motion_constraint_set_custom(
        &mut self, scene: &'static str, state: &'static str,
        values: &'static [(&'static str, &'static str, MotionCustomValue)],
    ) {
        self.motion_set_custom.insert((scene, state), values);
    }

    /// Register custom-attribute deltas for a stateful ViewTransition.
    pub fn install_motion_view_custom_delta(
        &mut self, scene: &'static str, transition: &'static str,
        values: &'static [(&'static str, MotionCustomValue)],
    ) {
        self.motion_view_custom_deltas.insert((scene, transition), values);
    }

    /// Register planar transform and depth deltas for a stateful ViewTransition.
    pub fn install_motion_view_native_delta(
        &mut self, scene: &'static str, transition: &'static str,
        values: &[(MotionProperty, f32)],
    ) {
        self.motion_view_native_deltas.insert((scene, transition), values.iter().map(|&(property, value)| {
            (property, MotionNativeValue::Dp(value))
        }).collect());
    }

    /// Register horizontal (`true`) or vertical (`false`) bias deltas.
    pub fn install_motion_view_bias_delta(
        &mut self, scene: &'static str, transition: &'static str, values: &[(bool, f32)],
    ) {
        self.motion_view_bias_deltas.insert((scene, transition), values.to_vec());
    }

    /// Register width (`true`) or height (`false`) percentage deltas.
    pub fn install_motion_view_percent_delta(
        &mut self, scene: &'static str, transition: &'static str, values: &[(bool, f32)],
    ) {
        self.motion_view_percent_deltas.insert((scene, transition), values.to_vec());
    }

    /// Register a dimension-ratio delta for a named stateful ViewTransition.
    pub fn install_motion_view_ratio_delta(&mut self, scene: &'static str, transition: &'static str, value: &'static str) -> bool {
        if parse_dimension_ratio(value).is_none() { return false; }
        self.motion_view_ratio_deltas.insert((scene, transition), value);
        true
    }

    /// Register dimension-limit deltas for a stateful ViewTransition.
    pub fn install_motion_view_size_delta(&mut self, scene: &'static str, transition: &'static str, values: &[(MotionSizeBound, MotionSizeValue)]) -> bool {
        if values.iter().any(|(bound, value)| !value.valid_for(*bound)) { return false; }
        if values.iter().any(|(_, value)| matches!(value, MotionSizeValue::Anchor(Some(target))
            if *target != "parent" && self.motion_start_node(scene).is_none_or(|root| !root.children.iter().any(|child| child.id == *target)))) { return false; }
        self.motion_view_size_deltas.insert((scene, transition), values.to_vec());
        true
    }

    fn motion_set_size_values(&self, scene: &'static str, state: &'static str) -> HashMap<(&'static str, MotionSizeBound), MotionSizeValue> {
        self.motion_runtime_set_size_bounds.get(&(scene, state)).cloned().unwrap_or_else(||
            self.motion_all_set_size_deltas.iter().filter_map(|(&(owner, child, bound), &value)| (owner == scene).then_some(((child, bound), value))).collect())
    }

    fn motion_set_ratio_values(&self, scene: &'static str, state: &'static str) -> HashMap<&'static str, String> {
        self.motion_runtime_set_ratios.get(&(scene, state)).cloned().unwrap_or_else(|| {
            self.motion_all_set_ratio_deltas.iter().filter_map(|(&(owner, child), value)| {
                (owner == scene).then_some((child, value.clone()))
            }).collect()
        })
    }

    fn motion_set_percent_values(&self, scene: &'static str, state: &'static str) -> HashMap<(&'static str, bool), f32> {
        self.motion_runtime_set_percents.get(&(scene, state)).cloned().unwrap_or_else(|| {
            self.motion_all_set_percent_deltas.iter().filter_map(|(&(owner, child, horizontal), &value)| {
                (owner == scene).then_some(((child, horizontal), value))
            }).collect()
        })
    }

    fn motion_set_bias_values(&self, scene: &'static str, state: &'static str) -> HashMap<(&'static str, bool), f32> {
        self.motion_runtime_set_biases.get(&(scene, state)).cloned().unwrap_or_else(|| {
            self.motion_all_set_bias_deltas.iter().filter_map(|(&(owner, child, horizontal), &value)| {
                (owner == scene).then_some(((child, horizontal), value))
            }).collect()
        })
    }

    /// Register transform deltas with authored dimension units.
    pub fn install_motion_view_native_typed_delta(
        &mut self, scene: &'static str, transition: &'static str,
        values: &[(MotionProperty, MotionNativeValue)],
    ) {
        self.motion_view_native_deltas.insert((scene, transition), values.to_vec());
    }

    fn motion_set_native_values(&self, scene: &'static str, state: &'static str) -> HashMap<(&'static str, MotionProperty), MotionNativeValue> {
        self.motion_runtime_set_native.get(&(scene, state)).cloned().unwrap_or_else(|| {
            let concrete = self.motion_selected_tag_set(scene, state);
            let mut values: HashMap<_, _> = self.motion_set_path_rotations.get(&(scene, concrete)).into_iter().flat_map(|values| values.iter())
                .map(|&(child, value)| ((child, MotionProperty::PathRotate), MotionNativeValue::Dp(value))).collect();
            values.extend(self.motion_set_progress_values.get(&(scene, concrete)).into_iter().flat_map(|values| values.iter())
                .map(|&(child, value)| ((child, MotionProperty::Progress), MotionNativeValue::Dp(value))));
            if !self.motion_set_path_rotations.contains_key(&(scene, concrete))
                && let Some((edges, active)) = self.motion_transitions.get(scene)
            {
                let edge = edges[*active];
                if edge.start_state == state || edge.end_state == state {
                    for &(child, start, end) in self.motion_scenes.get(scene).map_or(&[][..], |scene| scene.path_rotations) {
                        values.insert((child, MotionProperty::PathRotate), MotionNativeValue::Dp(if edge.start_state == state { start } else { end }));
                    }
                }
            }
            values.extend(self.motion_all_set_native_deltas.iter().filter_map(|(&(owner, child, property), &value)| {
                (owner == scene).then_some(((child, property), value))
            }));
            values
        })
    }

    fn motion_set_custom_values(&self, scene: &'static str, state: &'static str) -> HashMap<(&'static str, &'static str), MotionCustomValue> {
        self.motion_runtime_set_custom.get(&(scene, state)).cloned().unwrap_or_else(|| {
            let concrete = self.motion_selected_tag_set(scene, state);
            let mut values: HashMap<_, _> = self.motion_set_custom.get(&(scene, concrete))
                .map_or_else(HashMap::new, |values| values.iter().map(|&(child, name, value)| ((child, name), value)).collect());
            // Older generated scenes predate explicit endpoint metadata.
            if !self.motion_set_custom.contains_key(&(scene, concrete)) && let Some((edges, _)) = self.motion_transitions.get(scene) {
                for edge in edges.iter() {
                    let is_start = edge.start_state == state;
                    if !is_start && edge.end_state != state { continue; }
                    for track in edge.scene.custom_tracks {
                        if let Some(value) = if is_start { track.start } else { track.end } {
                            values.entry((track.target, track.name)).or_insert(value);
                        }
                    }
                }
            }
            for (&(owner, child, name), &value) in &self.motion_all_set_custom_deltas {
                if owner == scene { values.insert((child, name), value); }
            }
            values
        })
    }

    /// Register a constraint-tag delta for a named stateful ViewTransition.
    pub fn install_motion_view_constraint_tag_delta(
        &mut self, scene: &'static str, transition: &'static str, tag: &'static str,
    ) {
        self.motion_view_constraint_tag_deltas.insert((scene, transition), tag);
    }

    /// Register the default and variant set IDs for a responsive state.
    pub fn install_motion_responsive_tag_sets(
        &mut self, scene: &'static str, state: &'static str, sets: &'static [&'static str],
    ) {
        self.motion_responsive_tag_sets.insert((scene, state), sets);
        if self.motion_graph_current_state(scene) == Some(state) {
            self.apply_current_motion_state_tags(scene, state);
        }
    }

    fn motion_selected_tag_set<'a>(&self, scene: &str, state: &'a str) -> &'a str {
        let Some((edges, active)) = self.motion_transitions.get(scene).cloned() else { return state };
        let edge = edges[active];
        if edge.start_state == state && let Some(&concrete) = self.motion_inserted_edge_start_sets.get(&(scene, active)) {
            return concrete;
        }
        let slots = self.motion_playback.get(scene).map_or((0, 0), |p| p.responsive_slots);
        let slot = if edge.start_state == state { slots.0 } else if edge.end_state == state { slots.1 } else { 0 };
        self.motion_responsive_tag_sets.get(&(scene, state))
            .and_then(|sets| sets.get(slot)).copied().unwrap_or(state)
    }

    fn apply_current_motion_state_tags(&mut self, scene: &'static str, state: &str) {
        if let Some(tags) = self.motion_runtime_set_tags.get(&(scene, state)) {
            for (&child, tag) in tags {
                self.motion_constraint_tags.insert((scene, child), tag.clone());
            }
        } else {
            let set = self.motion_selected_tag_set(scene, state).to_owned();
            self.apply_motion_constraint_set_tags(scene, &set);
        }
    }

    fn apply_motion_constraint_set_tags(&mut self, scene: &'static str, state: &str) {
        if let Some(tags) = self.motion_set_tags.get(&(scene, state)) {
            for &(child, tag) in *tags {
                self.motion_constraint_tags.insert((scene, child), tag.to_owned());
            }
        }
        for (&(owner, child), tag) in &self.motion_all_set_tag_deltas {
            if owner == scene {
                self.motion_constraint_tags.insert((scene, child), tag.clone());
            }
        }
    }

    fn motion_view_matches_target(&self, scene: &str, transition: MotionViewTransition, child: &str) -> bool {
        if let Some(pattern) = self.motion_view_patterns.get(&(scene, transition.id)) {
            self.motion_constraint_tags.get(&(scene, child)).is_some_and(|tag| pattern.is_match(tag))
        } else {
            transition.targets.contains(&child)
        }
    }

    /// Attach this layout state to a shared-value registry. Existing values
    /// are observable immediately; only subsequent changes notify listeners.
    pub fn attach_motion_shared_values(&mut self, values: &MotionSharedValues) {
        self.synchronize_motion_shared_values();
        self.motion_shared_subscription = Some(values.subscribe(None, self.motion_shared_scene_keys()));
    }

    /// Attach a registry and supply a nonblocking callback to schedule a frame
    /// whenever a changed value is queued for this layout.
    pub fn attach_motion_shared_values_with_wake(&mut self, values: &MotionSharedValues,
        wake: impl Fn() + Send + Sync + 'static) {
        self.synchronize_motion_shared_values();
        self.motion_shared_subscription = Some(values.subscribe(Some(std::sync::Arc::new(wake)), self.motion_shared_scene_keys()));
    }

    fn motion_shared_scene_keys(&self) -> HashMap<&'static str, std::collections::HashSet<&'static str>> {
        self.motion_view_transitions.iter().map(|(&scene, entries)| (scene,
            entries.iter().filter_map(|entry| entry.shared_value.map(|(key, _, _)| key)).collect())).collect()
    }

    fn set_motion_shared_scene_keys(&mut self, scene: &'static str, transitions: &[MotionViewTransition]) {
        if let Some(subscription) = &self.motion_shared_subscription {
            let keys = transitions.iter().filter_map(|entry| entry.shared_value.map(|(key, _, _)| key)).collect();
            subscription.queue.state.lock().unwrap_or_else(|e| e.into_inner()).keys.insert(scene, keys);
        }
    }

    /// Dispatch queued registry changes. Rendering calls this automatically.
    pub fn synchronize_motion_shared_values(&mut self) -> usize {
        let Some(subscription) = &self.motion_shared_subscription else { return 0 };
        let events = std::mem::take(&mut subscription.queue.state.lock().unwrap_or_else(|e| e.into_inner()).events);
        events.into_iter().map(|(key, value)| self.dispatch_motion_shared_value(key, value)).sum()
    }

    /// Publish an integer to the attached registry. By default this is the
    /// process-wide registry. Returns the local transitions started.
    pub fn set_motion_shared_value(&mut self, key: &'static str, value: i32) -> usize {
        self.synchronize_motion_shared_values();
        if let Some(subscription) = &self.motion_shared_subscription {
            if !subscription.registry.set(key, value) { return 0; }
            return self.synchronize_motion_shared_values();
        }
        if self.motion_shared_values.get(key).copied().unwrap_or(-1) == value {
            return 0;
        }
        self.motion_shared_values.insert(key, value);
        self.dispatch_motion_shared_value(key, value)
    }

    fn dispatch_motion_shared_value(&mut self, key: &'static str, value: i32) -> usize {
        let mut scenes: Vec<_> = self
            .motion_view_transitions
            .iter()
            .map(|(&id, &entries)| (id, entries))
            .collect();
        scenes.sort_unstable_by_key(|&(id, _)| id);
        let mut started = 0;
        for (scene, entries) in scenes {
            for entry in entries {
                let Some((id, expected, equal)) = entry.shared_value else { continue };
                if id != key { continue; }
                let previous = self.motion_shared_listener_values.insert((scene, entry.id), value).unwrap_or(-1);
                if previous == value || (value == expected) != equal { continue; }
                // AndroidX shared-value listeners inspect direct children only.
                let targets: Vec<_> = self.motion_start_node(scene).map_or_else(Vec::new, |root|
                    root.children.iter().filter(|child| self.motion_view_matches_target(scene, *entry, child.id))
                        .map(|child| child.id).collect());
                if self.run_motion_view_transition_on(scene, entry.id, Some(&targets), false) {
                    started += 1;
                }
            }
        }
        started
    }

    pub fn motion_shared_value(&self, key: &str) -> Option<i32> {
        if let Some(subscription) = &self.motion_shared_subscription { subscription.registry.get(key) }
        else { self.motion_shared_values.get(key).copied() }
    }

    fn sample_view_custom_tracks(
        &mut self,
        scene: &'static str,
        entry: MotionViewTransition,
        progress: f32,
        endpoints: Option<&[(&'static str, &'static str, Option<MotionCustomValue>, Option<MotionCustomValue>)]>,
    ) {
        self.sample_view_custom_tracks_filtered(scene, entry, progress, endpoints, |_| false);
    }

    fn sample_view_custom_tracks_filtered(
        &mut self,
        scene: &'static str,
        entry: MotionViewTransition,
        progress: f32,
        endpoints: Option<&[(&'static str, &'static str, Option<MotionCustomValue>, Option<MotionCustomValue>)]>,
        skip: impl Fn(&str) -> bool,
    ) {
        for &track in entry.custom_tracks.iter().rev() {
            if skip(track.name) || (!track.target.is_empty() && track.target != entry.target) {
                continue;
            }
            let key = (scene, entry.target, track.name);
            let Some(first) = track.keys.first() else {
                continue;
            };
            let endpoint = endpoints.and_then(|values| values.iter().find(|(target, name, _, _)| {
                *target == entry.target && *name == track.name
            }));
            let track = MotionCustomTrack {
                start: if let Some((_, _, start, _)) = endpoint {
                    start.filter(|value| value.compatible(first.1))
                } else { None },
                end: if let Some((_, _, _, end)) = endpoint {
                    end.filter(|value| value.compatible(first.1))
                } else { None },
                ..track
            };
            if let Some(value) = track.sample(progress, self.effective_density(), self.effective_font_scale()) {
                self.motion_custom_values.insert(key, value);
            }
        }
    }

    /// Set or clear a tag used by MotionLayout ViewTransitions.
    pub fn set_motion_view_tag(
        &mut self,
        scene: &'static str,
        child: &'static str,
        tag: &'static str,
        present: bool,
    ) {
        let key = (scene, child, tag);
        if present {
            self.motion_view_tags.insert(key);
        } else {
            self.motion_view_tags.remove(&key);
        }
    }

    pub fn motion_view_has_tag(&self, scene: &str, child: &str, tag: &str) -> bool {
        self.motion_view_tags.contains(&(scene, child, tag))
    }

    fn finish_motion_view_transition(
        &mut self,
        scene: &'static str,
        transition: MotionViewTransition,
    ) {
        if let Some(tag) = transition.sets_tag {
            self.set_motion_view_tag(scene, transition.target, tag, true);
        }
        if let Some(tag) = transition.clears_tag {
            self.set_motion_view_tag(scene, transition.target, tag, false);
        }
    }

    /// Return the effective enablement of a named ViewTransition.
    pub fn motion_view_transition_enabled(&self, scene: &str, name: &str) -> Option<bool> {
        let (&id, transitions) = self.motion_view_transitions.get_key_value(scene)?;
        let transition = transitions.iter().find(|entry| entry.id == name)?;
        Some(
            self.motion_view_enabled
                .get(&(id, transition.id))
                .copied()
                .unwrap_or(!transition.disabled),
        )
    }

    /// Override the enablement of a named ViewTransition until its scene is reinstalled.
    pub fn set_motion_view_transition_enabled(
        &mut self,
        scene: &str,
        name: &str,
        enabled: bool,
    ) -> bool {
        let Some((&id, transitions)) = self.motion_view_transitions.get_key_value(scene) else {
            return false;
        };
        let Some(transition) = transitions.iter().find(|entry| entry.id == name) else {
            return false;
        };
        self.motion_view_enabled
            .insert((id, transition.id), enabled);
        true
    }

    /// Apply a named ViewTransition to its declared direct children.
    pub fn run_motion_view_transition(&mut self, scene: &str, name: &str) -> bool {
        self.run_motion_view_transition_on(scene, name, None, false)
    }

    /// Apply a named ViewTransition to explicit direct children.
    /// The supplied IDs override XML target matching. Tag gates still apply.
    pub fn run_motion_view_transition_on_children(
        &mut self,
        scene: &str,
        name: &str,
        children: &[&str],
    ) -> bool {
        self.run_motion_view_transition_on(scene, name, Some(children), true)
    }

    fn run_motion_view_transition_on(
        &mut self,
        scene: &str,
        name: &str,
        targets: Option<&[&str]>,
        first_independent_only: bool,
    ) -> bool {
        if self.motion_view_transition_enabled(scene, name) != Some(true) {
            return false;
        }
        let Some(transition) = self
            .motion_view_transitions
            .get(scene)
            .and_then(|entries| entries.iter().find(|entry| entry.id == name))
            .copied()
        else {
            return false;
        };
        let Some(start) = self.motion_start_node(scene) else {
            return false;
        };
        let dynamic_targets: Vec<_> = if targets.is_none() && self.motion_view_patterns.contains_key(&(scene, transition.id)) {
            start.children.iter().filter(|child| self.motion_view_matches_target(scene, transition, child.id)).map(|child| child.id).collect()
        } else { Vec::new() };
        let candidates = targets.unwrap_or_else(|| if self.motion_view_patterns.contains_key(&(scene, transition.id)) { &dynamic_targets } else { transition.targets });
        // AndroidX can run the temporary timeline for an explicitly supplied
        // nested view without a ConstraintOverride. Such a view has no direct
        // MotionController in that timeline, but completion tags still apply.
        let nested_no_delta = !transition.independent && transition.width.is_none() && transition.height.is_none()
            && transition.alpha.is_none() && transition.visibility.is_none() && transition.margins.iter().all(Option::is_none)
            && !self.motion_view_constraint_tag_deltas.contains_key(&(scene, transition.id))
            && !self.motion_view_custom_deltas.contains_key(&(scene, transition.id))
            && !self.motion_view_native_deltas.contains_key(&(scene, transition.id))
            && !self.motion_view_bias_deltas.contains_key(&(scene, transition.id))
            && !self.motion_view_percent_deltas.contains_key(&(scene, transition.id))
            && !self.motion_view_ratio_deltas.contains_key(&(scene, transition.id))
            && !self.motion_view_size_deltas.contains_key(&(scene, transition.id))
            && !self.motion_view_pivot_deltas.contains_key(&(scene, transition.id));
        let applicable: Vec<_> = candidates
            .iter()
            .enumerate()
            .filter(|(index, target)| !candidates[..*index].contains(target))
            .map(|(_, target)| target)
            .filter_map(|target| {
                if let Some(child) = start.children.iter().find(|child| child.id == *target) {
                    return Some(child.id);
                }
                // Nested independent overlays support positions, transforms,
                // alpha and custom tracks, including supported view setters.
                let view_property = |name| matches!(name,
                    "alpha" | "Alpha" | "rotation" | "Rotation" | "rotationX" | "RotationX" | "setRotationX" | "rotationY" | "RotationY" | "setRotationY" | "scaleX" | "ScaleX" | "scaleY" | "ScaleY"
                    | "translationX" | "TranslationX" | "translationY" | "TranslationY" | "translationZ" | "TranslationZ"
                    | "elevation" | "Elevation" | "pivotX" | "PivotX" | "pivotY" | "PivotY"
                    | "backgroundColor" | "BackgroundColor" | "textColor" | "TextColor" | "progress" | "Progress" | "setProgress");
                let visual_property = |property| matches!(property,
                        MotionProperty::Alpha | MotionProperty::Rotation | MotionProperty::RotationX | MotionProperty::RotationY | MotionProperty::PathRotate | MotionProperty::ScaleX | MotionProperty::ScaleY
                        | MotionProperty::TranslationX | MotionProperty::TranslationY | MotionProperty::TranslationZ | MotionProperty::Elevation
                        | MotionProperty::PivotX | MotionProperty::PivotY | MotionProperty::Progress);
                let supported_nested = transition.independent && transition.keys.iter().all(|track| visual_property(track.property))
                    && transition.cycles.iter().chain(transition.time_cycles).all(|track|
                        visual_property(track.property) || matches!(track.property, MotionProperty::Custom(name) if !view_property(name) || nested_custom_property(name).is_some() || nested_color_name(name)))
                    && transition.custom_tracks.iter().all(|track| !view_property(track.name) || nested_custom_property(track.name).is_some() || nested_color_name(track.name));
                if (supported_nested || nested_no_delta) && *target == start.id { Some(start.id) }
                else { (supported_nested || nested_no_delta).then(|| motion_descendant(start.children, target)).flatten().map(|child| child.id) }
            })
            .filter(|target| {
                let tagged = |tag| self.motion_view_has_tag(scene, target, tag);
                !target.is_empty()
                    && transition.if_tag_set.is_none_or(tagged)
                    && transition.if_tag_not_set.is_none_or(|tag| !tagged(tag))
            })
            .map(|target| MotionViewTransition {
                target,
                ..transition
            })
            .collect();
        if applicable.is_empty() {
            return false;
        }
        if transition.independent {
            let Some((&id, _)) = self.motion_scenes.get_key_value(scene) else {
                return false;
            };
            for transition in applicable.into_iter().take(if first_independent_only { 1 } else { usize::MAX }) {
                // AndroidX constructs the independent controller from the view's
                // current laid-out bounds when the transition is invoked.
                let position_baseline = self.motion_layout_derivatives.get(&(id, transition.target))
                    .map(|sample| (sample.rendered.rect, sample.rendered.parent))
                    .or_else(|| (transition.target == id).then(|| self.motion_descendant_roots.get(id).map(|root| {
                        let authored = start.view_transform().map_or([0.0; 2], |tr| [tr.tx_dp, tr.ty_dp]);
                        let runtime = self.view_translation.get(id).copied().unwrap_or([0.0; 2]);
                        let mut base = *root;
                        let host = self.motion_root_viewports.get(id).copied().unwrap_or_default();
                        base.x += self.dp(authored[0] + runtime[0]) - host.x;
                        base.y += self.dp(authored[1] + runtime[1]) - host.y;
                        (base, Rect { x: 0.0, y: 0.0, ..*root })
                    })).flatten())
                    .or_else(|| self.motion_collision_bounds.get(&(id, transition.target)).and_then(|(local, _, _)|
                        self.motion_descendant_roots.get(id).map(|root| {
                            let authored = motion_descendant(start.children, transition.target)
                                .and_then(Node::view_transform).map_or([0.0; 2], |tr| [tr.tx_dp, tr.ty_dp]);
                            let runtime = self.view_translation.get(transition.target).copied().unwrap_or([0.0; 2]);
                            let mut local = *local;
                            local.x += self.dp(authored[0] + runtime[0]);
                            local.y += self.dp(authored[1] + runtime[1]);
                            (local, Rect { x: 0.0, y: 0.0, ..*root })
                        })));
                let captured_view = (self.motion_independent_views.contains_key(&(id, transition.target))
                    || self.motion_finished_independent.contains_key(&(id, transition.target))
                    || self.motion_finished_temporary.get(id).is_some_and(|animation|
                        animation.view_transitions.iter().any(|entry| entry.target == transition.target)))
                    .then(|| self.motion_rendered_poses.get(&(id, transition.target)).copied()).flatten();
                let (captured_nested, captured_nested_depth) = if captured_view.is_none()
                    && (self.motion_independent_views.contains_key(&(id, transition.target))
                        || self.motion_finished_independent.contains_key(&(id, transition.target))) {
                    let target = if transition.target == id { Some(start) } else { motion_descendant(start.children, transition.target) };
                    let bounds = if transition.target == id { self.motion_descendant_roots.get(id).copied() }
                        else { self.motion_collision_bounds.get(&(id, transition.target)).map(|(local, _, _)| *local) };
                    let previous_scene = self.motion_collect_scene.replace(id);
                    let visual = target.zip(bounds).and_then(|(target, bounds)| nested_independent_visual(target, bounds, self));
                    let depth = target.and_then(|target| nested_independent_depth(target, self));
                    self.motion_collect_scene = previous_scene;
                    let runtime = self.view_translation.get(transition.target).copied().unwrap_or([0.0; 2]);
                    (visual.map(|(transform, pivot, alpha)| (transform, pivot, alpha, runtime, self.effective_density())),
                        depth.map(|depth| (depth, self.effective_density())))
                } else { (None, None) };
                self.motion_finished_independent.remove(&(id, transition.target));
                let order = self.motion_independent_sequence;
                self.motion_independent_sequence = self.motion_independent_sequence.saturating_add(1);
                self.motion_independent_views.insert(
                    (id, transition.target),
                    MotionIndependentView {
                        transition,
                        order,
                        captured_view,
                        captured_nested,
                        captured_nested_depth,
                        collision_pose: None,
                        triggers: self.motion_view_key_triggers.get(&(id, transition.id)).copied().unwrap_or(&[])
                            .iter().map(|trigger| (MotionKeyTrigger { target: transition.target,
                                receiver: if trigger.receiver.is_empty() { transition.target } else { trigger.receiver }, ..*trigger }, MotionTriggerState::default())).collect(),
                        time_phases: HashMap::new(),
                        time_values: HashMap::new(),
                        last_pointer: None,
                        last_frame: None,
                        progress: 0.0,
                        reversing: false,
                        position_baseline,
                        reported_forward: false,
                    },
                );
            }
            return true;
        }
        let Some(current) = self.motion_graph_current_state(scene) else {
            return false;
        };
        let Some(mut set) = self.clone_motion_constraint_set(scene, current) else {
            return false;
        };
        let Some((id, current, _)) = self.motion_set_base(scene, current) else {
            return false;
        };
        let had_runtime_set = self.motion_runtime_sets.contains_key(&(id, current));
        for entry in &applicable {
            for field in entry.replaced_size_fields().into_iter().flatten() {
                set.size_bounds.remove(&(entry.target, field));
            }
            entry.apply(&mut set.children);
            if let Some(tag) = self.motion_view_constraint_tag_deltas.get(&(id, entry.id)) {
                set.tags.insert(entry.target, (*tag).to_owned());
            }
            if let Some(values) = self.motion_view_custom_deltas.get(&(id, entry.id)) {
                for &(name, value) in *values { set.custom.insert((entry.target, name), value); }
            }
            if let Some(values) = self.motion_view_native_deltas.get(&(id, entry.id)) {
                for &(property, value) in values { set.native.insert((entry.target, property), value); }
            }
            if let Some(values) = self.motion_view_bias_deltas.get(&(id, entry.id)) {
                for &(horizontal, value) in values { set.biases.insert((entry.target, horizontal), value); }
            }
            if let Some(values) = self.motion_view_percent_deltas.get(&(id, entry.id)) {
                for &(horizontal, value) in values { set.percents.insert((entry.target, horizontal), value); }
            }
            if let Some(values) = self.motion_view_size_deltas.get(&(id, entry.id)) {
                for &(bound, value) in values {
                    set.size_bounds.insert((entry.target, bound), value);
                    set.explicit_size_fields.insert((entry.target, bound));
                }
            }
            if let Some(&value) = self.motion_view_ratio_deltas.get(&(id, entry.id)) {
                set.ratios.insert(entry.target, value.to_owned());
            }
            if let Some(&target) = self.motion_view_pivot_deltas.get(&(id, entry.id)) {
                set.set_pivot_target(entry.target, Some(target));
            }
        }
        if !self.animate_motion_constraint_set(scene, current, set, transition.duration) {
            return false;
        }
        let trigger_states: Vec<_> = applicable.iter().flat_map(|entry|
            self.motion_view_key_triggers.get(&(id, entry.id)).copied().unwrap_or(&[]).iter().map(move |trigger|
                (MotionKeyTrigger { target: entry.target,
                    receiver: if trigger.receiver.is_empty() { entry.target } else { trigger.receiver }, ..*trigger }, MotionTriggerState::default())))
            .collect();
        if let Some(animation) = self.motion_set_animations.get_mut(id) {
            animation.easing = transition.easing;
            animation.path_arc = transition.path_arc;
            animation.view_transitions.clone_from(&applicable);
            animation.triggers = trigger_states;
        }
        if transition.all_states {
            if !had_runtime_set {
                // Keep the new delta separate from XML-backed responsive variants.
                self.motion_runtime_sets.remove(&(id, current));
            }
            for ((owner, name), children) in &mut self.motion_runtime_sets {
                if *owner == id && *name != current {
                    for entry in &applicable {
                        entry.apply(std::sync::Arc::make_mut(children));
                    }
                }
            }
            if let Some(tag) = self.motion_view_constraint_tag_deltas.get(&(id, transition.id)).copied() {
                for entry in &applicable {
                    self.motion_all_set_tag_deltas.insert((id, entry.target), tag.to_owned());
                    for ((owner, _), tags) in &mut self.motion_runtime_set_tags {
                        if *owner == id { tags.insert(entry.target, tag.to_owned()); }
                    }
                }
            }
            if let Some(values) = self.motion_view_custom_deltas.get(&(id, transition.id)) {
                for entry in &applicable {
                    for &(name, value) in *values {
                        self.motion_all_set_custom_deltas.insert((id, entry.target, name), value);
                        for ((owner, _), custom) in &mut self.motion_runtime_set_custom {
                            if *owner == id { custom.insert((entry.target, name), value); }
                        }
                    }
                }
            }
            if let Some(values) = self.motion_view_native_deltas.get(&(id, transition.id)) {
                for entry in &applicable {
                    for &(property, value) in values {
                        self.motion_all_set_native_deltas.insert((id, entry.target, property), value);
                        for ((owner, _), native) in &mut self.motion_runtime_set_native {
                            if *owner == id { native.insert((entry.target, property), value); }
                        }
                    }
                }
            }
            if let Some(values) = self.motion_view_bias_deltas.get(&(id, transition.id)) {
                for entry in &applicable {
                    for &(horizontal, value) in values {
                        self.motion_all_set_bias_deltas.insert((id, entry.target, horizontal), value);
                        for ((owner, _), biases) in &mut self.motion_runtime_set_biases {
                            if *owner == id { biases.insert((entry.target, horizontal), value); }
                        }
                    }
                }
            }
            if let Some(values) = self.motion_view_percent_deltas.get(&(id, transition.id)) {
                for entry in &applicable {
                    for &(horizontal, value) in values {
                        self.motion_all_set_percent_deltas.insert((id, entry.target, horizontal), value);
                        for ((owner, _), percents) in &mut self.motion_runtime_set_percents {
                            if *owner == id { percents.insert((entry.target, horizontal), value); }
                        }
                    }
                }
            }
            for entry in &applicable {
                for field in entry.replaced_size_fields().into_iter().flatten() {
                    self.motion_all_set_size_deltas.remove(&(id, entry.target, field));
                    for ((owner, _), sizes) in &mut self.motion_runtime_set_size_bounds {
                        if *owner == id { sizes.remove(&(entry.target, field)); }
                    }
                }
            }
            if let Some(values) = self.motion_view_size_deltas.get(&(id, transition.id)) {
                for entry in &applicable { for &(bound, value) in values {
                    self.motion_all_set_size_deltas.insert((id, entry.target, bound), value);
                    for ((owner, _), sizes) in &mut self.motion_runtime_set_size_bounds {
                        if *owner == id { sizes.insert((entry.target, bound), value); }
                    }
                }}
            }
            if let Some(&value) = self.motion_view_ratio_deltas.get(&(id, transition.id)) {
                for entry in &applicable {
                    self.motion_all_set_ratio_deltas.insert((id, entry.target), value.to_owned());
                    for ((owner, _), ratios) in &mut self.motion_runtime_set_ratios {
                        if *owner == id { ratios.insert(entry.target, value.to_owned()); }
                    }
                }
            }
            if let Some(&target) = self.motion_view_pivot_deltas.get(&(id, transition.id)) {
                for entry in &applicable {
                    if entry.target != target {
                        self.motion_all_set_pivot_deltas.insert((id, entry.target), target);
                        for ((owner, _), pivots) in &mut self.motion_runtime_set_pivots {
                            if *owner == id { pivots.insert(entry.target, target); }
                        }
                    }
                }
            }
            let deltas = self.motion_all_states_deltas.entry(id).or_default();
            for entry in applicable {
                deltas.retain(|delta| delta.id != entry.id || delta.target != entry.target);
                deltas.push(entry);
            }
        }
        true
    }

    /// Restore the XML definition of a named set.
    pub fn reset_motion_constraint_set(&mut self, scene: &str, name: &str) -> bool {
        let Some((id, name, base)) = self.motion_set_base(scene, name) else {
            return false;
        };
        self.motion_layout_bounds_cache.remove(id);
        if let Some(mut initial) = self.motion_inserted_set_defaults.get(&(id, name)).cloned() {
            if let Some(deltas) = self.motion_all_states_deltas.get(id) {
                for delta in deltas {
                    delta.apply(&mut initial.children);
                    for field in delta.replaced_size_fields().into_iter().flatten() {
                        initial.size_bounds.remove(&(delta.target, field));
                    }
                }
            }
            for (&(owner, child), tag) in &self.motion_all_set_tag_deltas {
                if owner == id { initial.tags.insert(child, tag.clone()); }
            }
            for (&(owner, child, key), &value) in &self.motion_all_set_custom_deltas {
                if owner == id { initial.custom.insert((child, key), value); }
            }
            for (&(owner, child, property), &value) in &self.motion_all_set_native_deltas {
                if owner == id { initial.native.insert((child, property), value); }
            }
            for (&(owner, child, axis), &value) in &self.motion_all_set_bias_deltas {
                if owner == id { initial.biases.insert((child, axis), value); }
            }
            for (&(owner, child, axis), &value) in &self.motion_all_set_percent_deltas {
                if owner == id { initial.percents.insert((child, axis), value); }
            }
            for (&(owner, child), value) in &self.motion_all_set_ratio_deltas {
                if owner == id { initial.ratios.insert(child, value.clone()); }
            }
            for (&(owner, child, bound), &value) in &self.motion_all_set_size_deltas {
                if owner == id {
                    initial.size_bounds.insert((child, bound), value);
                    initial.explicit_size_fields.insert((child, bound));
                }
            }
            for (&(owner, child), &target) in &self.motion_all_set_pivot_deltas {
                if owner == id { initial.pivot_targets.insert(child, target); }
            }
            return self.update_motion_constraint_set_inner(id, name, initial, true);
        }
        self.motion_runtime_set_tags.remove(&(id, name));
        self.motion_runtime_set_custom.remove(&(id, name));
        self.motion_runtime_set_native.remove(&(id, name));
        self.motion_runtime_set_biases.remove(&(id, name));
        self.motion_runtime_set_percents.remove(&(id, name));
        self.motion_runtime_set_ratios.remove(&(id, name));
        self.motion_runtime_set_size_bounds.remove(&(id, name));
        self.motion_runtime_set_pivots.remove(&(id, name));
        self.motion_runtime_set_visibility_modes.remove(&(id, name));
        self.motion_runtime_set_source_config.remove(&(id, name));
        self.refresh_generated_motion_source_config(id, name);
        let removed = self.motion_runtime_sets.remove(&(id, name)).is_some();
        if removed { self.motion_descendant_roots.remove(id); }
        if removed { self.refresh_motion_animation_destination(id, name, base); }
        if removed && self.motion_current_state(id) == Some(name) {
            self.apply_current_motion_state_tags(id, name);
        }
        removed
    }

    fn motion_runtime_endpoints(&self, scene: &str) -> [Option<std::sync::Arc<[Node]>>; 2] {
        let Some((id, (edges, active))) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else {
            return [None, None];
        };
        let edge = edges[active];
        let start = self.motion_start_node(id).unwrap_or(edge.start);
        let end = self.motion_scenes[id].end;
        [
            self.edited_motion_children(id, edge.start_state, start.children),
            self.edited_motion_children(id, edge.end_state, end.children),
        ]
    }

    /// The current endpoint constraint set, including spring overshoot beyond it.
    /// A temporary replacement reports its internal start before playback and
    /// no current state while in flight, as AndroidX does.
    pub fn motion_current_state(&self, id: &str) -> Option<&'static str> {
        if let Some(animation) = self.motion_set_animations.get(id) {
            return if animation.listener_progress <= 0.0 { Some("@androidx/view_transition") } else { None };
        }
        self.motion_graph_current_state(id)
    }

    fn motion_graph_current_state(&self, id: &str) -> Option<&'static str> {
        let (transitions, active) = self.motion_transitions.get(id)?;
        let progress = self.motion_graph_progress(id);
        if self.motion_dynamic_starts.contains_key(id) && progress < 1.0 { return None; }
        if progress <= 0.0 { Some(transitions[*active].start_state) }
        else if progress >= 1.0 { Some(transitions[*active].end_state) }
        else { None }
    }

    // Build an implicit edge when one endpoint is a runtime-inserted set.
    fn ensure_inserted_motion_edge(&mut self, id: &'static str, from: &str, to: &str) -> Option<usize> {
        self.ensure_inserted_motion_edge_with_template(id, from, to, None, None)
    }

    fn ensure_inserted_motion_edge_with_template(&mut self, id: &'static str, from: &str, to: &str, template_name: Option<&str>, explicit_template: Option<usize>) -> Option<usize> {
        let (_, from, start) = self.motion_set_base(id, from)?;
        let (_, to, end) = self.motion_set_base(id, to)?;
        if !self.motion_inserted_set_bases.contains_key(&(id, from))
            && !self.motion_inserted_set_bases.contains_key(&(id, to)) { return None; }
        let resolved_start = self.motion_selected_tag_set(id, from);
        let source_config = self.motion_source_config(id, from);
        let duration = self.motion_scene_default_durations.get(id).copied().unwrap_or(0.4);
        let template_index = explicit_template.or_else(|| template_name.and_then(|name| self.motion_transition_templates.iter().find_map(|(&(owner, target), &index)|
                (owner == id && target == Some(name)).then_some(index))))
            .or_else(|| self.motion_transition_templates.get(&(id, Some(to))).copied())
            .or_else(|| self.motion_transition_templates.get(&(id, None)).copied());
        let (edges, _) = self.motion_transitions.get_mut(id)?;
        if let Some(index) = edges.iter().enumerate().find_map(|(index, edge)|
            (edge.start_state == from && edge.end_state == to &&
             self.motion_inserted_edge_templates.get(&(id, index)).copied() == explicit_template).then_some(index)) {
            let edge = &mut std::sync::Arc::make_mut(edges)[index];
            edge.start = start;
            source_config.apply(&mut edge.scene);
            self.motion_inserted_edge_start_sets.insert((id, index), resolved_start);
            self.motion_inserted_edge_source_config.insert((id, index), source_config);
            if let Some(policy) = template_index.and_then(|source| self.motion_layout_policies.get(&(id, Some(source))).copied()) {
                self.motion_layout_policies.insert((id, Some(index)), policy);
            } else if template_index.is_none() {
                self.motion_layout_policies.insert((id, Some(index)), MotionLayoutPolicy::IgnoreRequest);
            } else {
                self.motion_layout_policies.remove(&(id, Some(index)));
            }
            return Some(index);
        }
        let mut edge = MotionTransition { id: "", start_state: from, end_state: to, disabled: false,
            start_variants: &[], end_variants: &[], responsive_pairs: &[], disable_intra_auto: false,
            start, scene: MotionScene { end, duration, easing: MotionEasing::EaseInOut,
                path_arc: MotionPathArc::Unspecified, child_path_arcs: &[], stagger: 0.0,
                auto_transition: MotionAutoTransition::None, stagger_weights: &[], on_click: &[], swipe: None,
                property_tracks: &[], custom_tracks: &[], visibility_modes: &[], cycles: &[], time_cycles: &[],
                position_tracks: &[], key_triggers: &[], pivot_targets: &[], path_rotations: &[], quantizers: &[], relative_targets: &[] } };
        if let Some(template) = template_index.and_then(|index| edges.get(index)) {
            edge.scene = MotionScene { end, on_click: &[], swipe: None, auto_transition: MotionAutoTransition::None, ..template.scene };
        }
        source_config.apply(&mut edge.scene);
        let mut updated = edges.to_vec();
        let index = updated.len();
        updated.push(edge);
        *edges = updated.into();
        self.motion_inserted_edge_start_sets.insert((id, index), resolved_start);
        if let Some(template) = explicit_template { self.motion_inserted_edge_templates.insert((id, index), template); }
        self.motion_inserted_edge_source_config.insert((id, index), source_config);
        if let Some(policy) = template_index.and_then(|source| self.motion_layout_policies.get(&(id, Some(source))).copied()) {
            self.motion_layout_policies.insert((id, Some(index)), policy);
        } else if template_index.is_none() {
            self.motion_layout_policies.insert((id, Some(index)), MotionLayoutPolicy::IgnoreRequest);
        }
        if let Some(source) = template_index {
            // Template metadata is indexed by edge and responsive pair. The
            // generated edge currently uses the template's base pair.
            macro_rules! copy_keys4 {
                ($map:ident) => {{
                    let entries: Vec<_> = self.$map.iter().filter_map(|(&(owner, edge, pair, key), value)|
                        (owner == id && edge == source && pair == 0).then(|| ((owner, index, 0, key), value.clone()))).collect();
                    self.$map.extend(entries);
                }};
            }
            macro_rules! copy_keys5 {
                ($map:ident) => {{
                    let entries: Vec<_> = self.$map.iter().filter_map(|(&(owner, edge, pair, a, b), value)|
                        (owner == id && edge == source && pair == 0).then(|| ((owner, index, 0, a, b), value.clone()))).collect();
                    self.$map.extend(entries);
                }};
            }
            copy_keys4!(motion_trigger_key_groups);
            copy_keys4!(motion_trigger_key_order);
            copy_keys4!(motion_trigger_key_identity);
            copy_keys4!(motion_trigger_key_patterns);
            copy_keys5!(motion_position_key_patterns);
            copy_keys5!(motion_position_key_fits);
            copy_keys5!(motion_property_key_candidates);
            copy_keys5!(motion_custom_key_candidates);
            copy_keys5!(motion_cycle_key_candidates);
            copy_keys5!(motion_time_cycle_key_candidates);
            let group = self.motion_trigger_edge_groups.get(&(id, source)).copied().unwrap_or(source);
            self.motion_trigger_edge_groups.insert((id, index), group);
            self.motion_position_patterns_dirty.insert(id);
            self.motion_trigger_patterns_dirty.insert(id);
        }
        Some(index)
    }

    /// Immediately place the scene at a named constraint set or responsive state.
    pub fn set_motion_state(&mut self, scene: &str, state: &str) -> bool {
        let Some((id, (edges, active))) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else {
            return false;
        };
        let endpoint = |edge: MotionTransition| {
            if edge.start_state == state {
                Some(0.0)
            } else if edge.end_state == state {
                Some(1.0)
            } else {
                None
            }
        };
        let selected = endpoint(edges[active])
            .map(|progress| (active, progress))
            .or_else(|| {
                edges.iter().enumerate().find_map(|(index, &edge)| {
                    endpoint(edge).map(|progress| (index, progress))
                })
            });
        let selected = selected.or_else(|| {
            let origin = self.motion_graph_current_state(id).unwrap_or(edges[active].start_state);
            self.ensure_inserted_motion_edge(id, origin, state).map(|index| (index, 1.0))
        });
        let Some((index, progress)) = selected else {
            return false;
        };
        self.activate_motion_transition(id, index, progress);
        self.apply_current_motion_state_tags(id, state);
        true
    }

    /// Jump to a state, retaining the active edge when the state is one of its endpoints.
    /// This also cancels playback when called during a transition.
    pub fn jump_motion_to_state(&mut self, scene: &str, state: &str) -> bool {
        let Some((id, (edges, active))) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else {
            return false;
        };
        let edge = edges[active];
        if edge.start_state == state && !self.motion_dynamic_starts.contains_key(id) {
            self.set_motion_progress(id, 0.0);
            true
        } else if edge.end_state == state {
            self.set_motion_progress(id, 1.0);
            true
        } else {
            self.set_motion_state(id, state)
        }
    }

    /// Select an explicit transition by XML ID, keeping a shared end state if present.
    pub fn select_motion_transition(&mut self, id: &str, transition_id: &str) -> bool {
        let Some((transitions, _)) = self.motion_transitions.get(id) else {
            return false;
        };
        let Some(next) = transitions
            .iter()
            .position(|edge| !edge.id.is_empty() && edge.id == transition_id)
        else {
            return false;
        };
        self.select_motion_transition_index(id, next)
    }

    /// Select a declared transition by the order returned by `motion_defined_transitions`.
    pub fn select_motion_defined_transition(&mut self, id: &str, declared_index: usize) -> bool {
        let Some((edges, _)) = self.motion_transitions.get(id) else { return false; };
        let next = if let Some(indices) = self.motion_declared_transition_indices.get(id) {
            indices.get(declared_index).copied()
        } else {
            edges.iter().enumerate().filter(|(_, edge)| !edge.id.is_empty()).nth(declared_index).map(|(index, _)| index)
        };
        next.is_some_and(|next| self.select_motion_transition_index(id, next))
    }

    /// Select the transition for an ordered pair of known states and seek to its start.
    pub fn set_motion_transition_between(&mut self, scene: &str, start: &str, end: &str) -> bool {
        let Some((id, (edges, active))) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else { return false; };
        let resolve = |name: &str| -> Option<&'static str> {
            let sets = self.motion_responsive_tag_sets.get(&(id, name))?;
            let variants = edges.iter().find_map(|edge| {
                if edge.start_state == name && !edge.start_variants.is_empty() { Some(edge.start_variants) }
                else if edge.end_state == name && !edge.end_variants.is_empty() { Some(edge.end_variants) }
                else { None }
            }).unwrap_or(&[]);
            let density = self.dp(1.0);
            let font_scale = self.effective_font_scale();
            let units = self.motion_variant_units.get(&(id, name));
            let slot = variants.iter().enumerate().find(|(index, variant)| variant.matches(
                -1.0 / density, -1.0 / density,
                units.and_then(|units| units.get(*index)).copied().unwrap_or_default(), density, font_scale,
            )).map_or(0, |(index, _)| index + 1);
            sets.get(slot).copied()
        };
        let mapped_start = resolve(start).unwrap_or(start);
        let mapped_end = resolve(end).unwrap_or(end);
        let next = if edges[active].start_state == start && edges[active].end_state == end {
            Some(active)
        } else {
            edges.iter().position(|edge| (edge.start_state == mapped_start && edge.end_state == mapped_end)
                || (edge.start_state == start && edge.end_state == end))
        };
        let next = if self.motion_inserted_set_bases.contains_key(&(id, mapped_start))
            || self.motion_inserted_set_bases.contains_key(&(id, mapped_end)) {
            self.ensure_inserted_motion_edge_with_template(id, mapped_start, mapped_end, Some(end), None).or(next)
        } else { next };
        let Some(next) = next else { return false; };
        if next != active || self.motion_dynamic_starts.contains_key(id)
            || self.motion_set_animations.contains_key(id)
            || self.motion_playback.get(id).is_some_and(|p| p.completed_temporary_duration.is_some())
        {
            self.register_generated_motion_transition(id, next);
        }
        self.activate_motion_transition(id, next, 0.0);
        true
    }

    fn select_motion_transition_index(&mut self, id: &str, next: usize) -> bool {
        let current_state = self.motion_current_state(id);
        let Some((id, (transitions, _))) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else { return false; };
        let Some(edge) = transitions.get(next) else { return false; };
        let initial = if current_state == Some(edge.end_state) {
            1.0
        } else {
            0.0
        };
        self.activate_motion_transition(id, next, initial);
        true
    }

    /// Override the active edge's path arc, or pass None to restore its XML value.
    pub fn set_motion_transition_path_arc(
        &mut self,
        scene: &str,
        arc: Option<MotionPathArc>,
    ) -> bool {
        let Some((&id, _)) = self.motion_scenes.get_key_value(scene) else {
            return false;
        };
        let active = self
            .motion_transitions
            .get(scene)
            .map(|(_, active)| *active);
        if let Some(arc) = arc {
            self.motion_transition_arcs.insert((id, active), arc);
        } else {
            self.motion_transition_arcs.remove(&(id, active));
        }
        true
    }

    fn effective_motion_scene(&self, id: &str) -> Option<MotionScene> {
        let (&id, &scene) = self.motion_scenes.get_key_value(id)?;
        let active = self.motion_transitions.get(id).map(|(_, active)| *active);
        let path_arc = self
            .motion_transition_arcs
            .get(&(id, active))
            .copied()
            .unwrap_or(scene.path_arc);
        let mut swipe = if self.motion_dynamic_starts.contains_key(id) {
            None
        } else { scene.swipe };
        if let Some(swipe) = &mut swipe && swipe.spring.is_some()
            && let Some(config) = active.and_then(|edge| self.motion_spring_configs.get(&(id, edge)).copied()) {
            swipe.spring = Some(config);
        }
        Some(MotionScene { path_arc, swipe, ..scene })
    }

    /// Return the active transition's effective duration in seconds.
    pub fn motion_transition_duration(&self, scene: &str) -> Option<f64> {
        if let Some(animation) = self.motion_set_animations.get(scene) { return Some(animation.duration); }
        if let Some(duration) = self.motion_playback.get(scene).and_then(|playback| playback.completed_temporary_duration) { return Some(duration); }
        let (&id, definition) = self.motion_scenes.get_key_value(scene)?;
        let edge = self
            .motion_transitions
            .get(scene)
            .map(|(_, active)| *active);
        Some(
            self.motion_transition_durations
                .get(&(id, edge))
                .copied()
                .unwrap_or(definition.duration),
        )
    }

    /// Override the active transition duration. AndroidX clamps values below 8 ms.
    pub fn set_motion_transition_duration(&mut self, scene: &str, milliseconds: u32) -> bool {
        let Some((&id, _)) = self.motion_scenes.get_key_value(scene) else {
            return false;
        };
        let duration = f64::from(milliseconds.max(8)) / 1000.0;
        if let Some(animation) = self.motion_set_animations.get_mut(id) {
            if let Some(started) = &mut animation.started {
                *started += f64::from(animation.listener_progress) * (animation.duration - duration);
            }
            animation.duration = duration;
            return true;
        }
        if let Some(playback) = self.motion_playback.get_mut(id)
            && playback.completed_temporary_duration.is_some()
        {
            playback.completed_temporary_duration = Some(duration);
            return true;
        }
        let edge = self
            .motion_transitions
            .get(scene)
            .map(|(_, active)| *active);
        self.motion_transition_durations
            .insert((id, edge), f64::from(milliseconds.max(8)) / 1000.0);
        true
    }

    fn motion_edge_enabled(&self, scene: &'static str, edge: MotionTransition) -> bool {
        self.motion_transition_enabled
            .get(&(scene, edge.id))
            .copied()
            .unwrap_or(!edge.disabled)
    }

    /// Return a snapshot of a named transition, including runtime overrides.
    pub fn motion_transition_definition(&self, scene: &str, name: &str) -> Option<MotionTransition> {
        let (id, (edges, _)) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active)))?;
        let (index, _) = edges.iter().enumerate().find(|(_, edge)| !edge.id.is_empty() && edge.id == name)?;
        self.motion_transition_snapshot(id, index)
    }

    fn motion_transition_snapshot(&self, id: &'static str, index: usize) -> Option<MotionTransition> {
        let (edges, _) = self.motion_transitions.get(id)?;
        let mut edge = *edges.get(index)?;
        edge.disabled = !self.motion_edge_enabled(id, edge);
        if let Some(duration) = self.motion_transition_durations.get(&(id, Some(index))) {
            edge.scene.duration = *duration;
        }
        if let Some(arc) = self.motion_transition_arcs.get(&(id, Some(index))) {
            edge.scene.path_arc = *arc;
        }
        Some(edge)
    }

    fn register_generated_motion_transition(&mut self, id: &'static str, index: usize) {
        let Some((edges, _)) = self.motion_transitions.get(id).cloned() else { return; };
        if edges.get(index).is_none_or(|edge| !edge.id.is_empty()) { return; }
        let indices = self.motion_declared_transition_indices.entry(id).or_insert_with(||
            edges.iter().enumerate().filter_map(|(index, edge)| (!edge.id.is_empty()).then_some(index)).collect());
        if !indices.contains(&index) { indices.push(index); }
    }

    /// Identify declared graph edges, excluding edges synthesized from templates.
    pub fn install_motion_declared_transition_indices(&mut self, scene: &str, indices: &[usize]) -> bool {
        let Some((id, (edges, _))) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else { return false; };
        if indices.iter().enumerate().any(|(i, index)| *index >= edges.len() || indices[..i].contains(index)) { return false; }
        self.motion_declared_transition_indices.insert(id, indices.to_vec());
        true
    }

    /// Snapshot declared transitions in declaration order, without generated edges.
    pub fn motion_defined_transitions(&self, scene: &str) -> Option<Vec<MotionTransition>> {
        let (id, (edges, _)) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active)))?;
        let indices: Vec<usize> = self.motion_declared_transition_indices.get(id).cloned().unwrap_or_else(||
            edges.iter().enumerate().filter_map(|(index, edge)| (!edge.id.is_empty()).then_some(index)).collect());
        Some(indices.into_iter().filter_map(|index| self.motion_transition_snapshot(id, index)).collect())
    }

    /// Return the ID of the active edge, or an empty ID for a generated edge.
    pub fn active_motion_transition(&self, scene: &str) -> Option<&'static str> {
        let (edges, active) = self.motion_transitions.get(scene)?;
        Some(if self.motion_dynamic_starts.contains_key(scene) || self.motion_set_animations.contains_key(scene)
            || self.motion_playback.get(scene).is_some_and(|p| p.completed_temporary_duration.is_some()) { "" } else { edges[*active].id })
    }

    /// Return the active transition's start state, or None for an unknown captured start.
    pub fn motion_start_state(&self, scene: &str) -> Option<&'static str> {
        let (edges, active) = self.motion_transitions.get(scene)?;
        if self.motion_set_animations.contains_key(scene)
            || self.motion_playback.get(scene).is_some_and(|p| p.completed_temporary_duration.is_some())
        {
            Some("@androidx/view_transition")
        } else if self.motion_dynamic_starts.contains_key(scene) {
            None
        } else {
            Some(edges[*active].start_state)
        }
    }

    /// Return the destination state of the active transition.
    pub fn motion_end_state(&self, scene: &str) -> Option<&'static str> {
        let (edges, active) = self.motion_transitions.get(scene)?;
        if let Some(animation) = self.motion_set_animations.get(scene) {
            Some(animation.destination)
        } else if self.motion_playback.get(scene).is_some_and(|p| p.completed_temporary_duration.is_some()) {
            self.motion_graph_current_state(scene)
        } else {
            Some(edges[*active].end_state)
        }
    }

    /// Inspect a named transition's effective input enablement.
    pub fn motion_transition_enabled(&self, scene: &str, name: &str) -> Option<bool> {
        let (id, (edges, _)) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active)))?;
        let edge = edges
            .iter()
            .find(|edge| !edge.id.is_empty() && edge.id == name)?;
        Some(self.motion_edge_enabled(id, *edge))
    }

    /// Enable or disable a named transition for user gestures.
    pub fn set_motion_transition_enabled(
        &mut self,
        scene: &str,
        name: &str,
        enabled: bool,
    ) -> bool {
        let Some((id, (edges, active))) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else {
            return false;
        };
        let Some(index) = edges
            .iter()
            .position(|edge| !edge.id.is_empty() && edge.id == name)
        else {
            return false;
        };
        self.motion_transition_enabled
            .insert((id, edges[index].id), enabled);
        if !enabled && index == active {
            let playback = self.motion_playback.entry(id).or_default();
            playback.drag = None;
            playback.nested_scroll = None;
            if playback.target.is_none()
                && let Some(current) = self.motion_graph_current_state(id)
                && let Some((next, edge)) = edges.iter().enumerate().find(|(candidate, edge)| {
                    *candidate != active
                        && (edge.start_state == current || edge.end_state == current)
                        && self.motion_edge_enabled(id, **edge)
                })
            {
                self.activate_motion_transition(
                    id,
                    next,
                    if edge.end_state == current { 1.0 } else { 0.0 },
                );
            }
        }
        true
    }

    fn activate_motion_transition(&mut self, id: &'static str, next: usize, initial: f32) {
        let (edges, active) = self.motion_transitions[id].clone();
        let previous = edges[active];
        let edge = edges[next];
        let slots = self.motion_playback.get(id).map_or((0, 0), |p| p.responsive_slots);
        let retained_slot = |state, variants: &[MotionStateVariant]| {
            if state == previous.start_state && variants == previous.start_variants {
                slots.0
            } else if state == previous.end_state && variants == previous.end_variants {
                slots.1
            } else {
                0
            }
        };
        let start = retained_slot(edge.start_state, edge.start_variants);
        let end = retained_slot(edge.end_state, edge.end_variants);
        if let Some(scene) = self.motion_scenes.get(id) {
            for (&(owner, index), &trigger_state) in &self.motion_trigger_states {
                if owner == id && let Some(&trigger) = scene.key_triggers.get(index) {
                    let group = self.motion_trigger_edge_groups.get(&(id, active)).copied().unwrap_or(active);
                    self.motion_trigger_history.insert((id, group, index), (trigger, trigger_state));
                    let pair = slots.0 * (1 + previous.end_variants.len()) + slots.1;
                    if let Some(&identity) = self.motion_trigger_key_identity.get(&(id, active, pair, index)) {
                        self.motion_trigger_identity_history.insert((id, group, identity), trigger_state);
                    }
                }
            }
        }
        // Selecting an edge rebuilds the scene but does not redraw the views.
        // Keep their last rendered values available for a subsequent immediate
        // retarget, while install_motion_scene still invalidates derivatives.
        let poses: Vec<_> = self.motion_rendered_poses.iter().filter_map(|(&key, &value)| (key.0 == id).then_some((key, value))).collect();
        let custom: Vec<_> = self.motion_custom_values.iter().filter_map(|(&key, &value)| (key.0 == id).then_some((key, value))).collect();
        let click_listener_state = self.motion_playback.get(id).and_then(|playback| playback.click_listener_state);
        self.motion_transitions.insert(id, (edges, next));
        self.install_motion_scene_inner(id, edge.scene);
        self.motion_rendered_poses.extend(poses);
        self.motion_custom_values.extend(custom);
        self.set_motion_progress(id, initial);
        self.motion_playback.entry(id).or_default().click_listener_state = click_listener_state;
        self.apply_motion_variant_pair(id, edge, start, end);
        if let Some(scene) = self.motion_scenes.get(id) {
            let pair = start * (1 + edge.end_variants.len()) + end;
            for (index, trigger) in scene.key_triggers.iter().enumerate() {
                let group = self.motion_trigger_edge_groups.get(&(id, next)).copied().unwrap_or(next);
                if !self.motion_trigger_key_identity.contains_key(&(id, next, pair, index))
                    && let Some(&(saved, state)) = self.motion_trigger_history.get(&(id, group, index)) && saved == *trigger {
                    self.motion_trigger_states.insert((id, index), state);
                }
            }
        }
        self.reset_motion_listener(id, initial);
    }

    fn retarget_motion_from_rendered(&mut self, id: &'static str, destination: &str) -> bool {
        let Some((edges, active)) = self.motion_transitions.get(id).cloned() else { return false; };
        let next = edges.iter().position(|edge| edge.end_state == destination && edge.id.is_empty())
            .or_else(|| edges.iter().position(|edge| edge.end_state == destination))
            .or_else(|| self.ensure_inserted_motion_edge(id, edges[active].end_state, destination));
        let Some(next) = next else { return false; };
        let edge = self.motion_transitions[id].0[next];
        let poses: Option<HashMap<_, _>> = edge.start.children.iter().map(|child| {
            self.motion_rendered_poses.get(&(id, child.id)).map(|sample| (child.id, *sample))
        }).collect();
        let Some(poses) = poses else { return false; };
        let custom = self.motion_custom_values.iter().filter_map(|(&(owner, child, name), &value)|
            (owner == id).then_some(((child, name), value))).collect();
        let previous_interpolator = self.motion_set_animations.get(id).map(|animation| animation.easing)
            .or_else(|| self.motion_playback.get(id).and_then(|playback| playback.last_progress_interpolator));
        self.activate_motion_transition(id, next, 0.0);
        self.play_motion(id, true);
        self.motion_playback.entry(id).or_default().last_progress_interpolator = previous_interpolator;
        self.motion_dynamic_starts.insert(id, MotionDynamicStart { poses, custom, easing: previous_interpolator.unwrap_or(MotionEasing::Linear) });
        true
    }

    /// Animate toward a named ConstraintSet using the active edge or an exact outgoing edge.
    pub fn transition_motion_to_state(&mut self, id: &str, destination: &str) -> bool {
        let Some((id, (edges, active))) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else {
            return false;
        };
        if self.motion_set_animations.get(id).is_some_and(|animation| animation.destination == destination) {
            return true;
        }
        if self.motion_set_animations.get(id).is_some_and(|animation| animation.listener_progress > 0.0) {
            return self.retarget_motion_from_rendered(id, destination);
        }
        let current = self.motion_graph_current_state(id);
        if current.is_some_and(|state| self.motion_inserted_set_bases.contains_key(&(id, state)))
            && let Some(&base) = self.motion_responsive_tag_sets.get(&(id, destination)).and_then(|sets| sets.first())
        {
            return self.transition_motion_to_state(id, base);
        }
        if current == Some(destination) {
            return true;
        }
        if current.is_some_and(|current| self.motion_responsive_tag_sets.get(&(id, destination))
            .is_some_and(|sets| sets.contains(&current))) {
            return true;
        }
        let edge = edges[active];
        if (edge.start_state == destination && !self.motion_dynamic_starts.contains_key(id))
            || edge.end_state == destination {
            self.play_motion(id, edge.end_state == destination);
            return true;
        }
        let Some(origin) = current else {
            return self.retarget_motion_from_rendered(id, destination);
        };
        let next = edges
            .iter()
            .position(|edge| edge.start_state == origin && edge.end_state == destination)
            ;
        let next = if self.motion_inserted_set_bases.contains_key(&(id, origin))
            || self.motion_inserted_set_bases.keys().any(|&(owner, name)| owner == id && name == destination) {
            self.ensure_inserted_motion_edge(id, origin, destination).or(next)
        } else { next };
        let Some(next) = next else {
            return false;
        };
        self.register_generated_motion_transition(id, next);
        self.activate_motion_transition(id, next, 0.0);
        self.play_motion(id, true);
        true
    }

    /// Animate to a state with an optional one-run duration in milliseconds.
    /// As in AndroidX, nonpositive values use the selected transition's duration.
    pub fn transition_motion_to_state_with_duration(&mut self, id: &str, destination: &str, milliseconds: i32) -> bool {
        if let Some(animation) = self.motion_set_animations.get_mut(id)
            && animation.destination == destination
        {
            if milliseconds > 0 {
                let duration = f64::from(milliseconds) / 1000.0;
                if let Some(started) = &mut animation.started {
                    *started += f64::from(animation.listener_progress) * (animation.duration - duration);
                }
                animation.duration = duration;
            }
            return true;
        }
        let already_there = self.motion_graph_current_state(id) == Some(destination)
            && !self.motion_set_animations.get(id).is_some_and(|animation| animation.listener_progress > 0.0);
        if !self.transition_motion_to_state(id, destination) {
            return false;
        }
        if !already_there && milliseconds > 0 {
            let (&id, _) = self.motion_scenes.get_key_value(id).unwrap();
            self.motion_playback.entry(id).or_default().transition_duration_override = Some(f64::from(milliseconds) / 1000.0);
        }
        true
    }

    /// Select a responsive destination using physical-pixel screen dimensions.
    /// A width or height of -1 follows AndroidX's unspecified-size behavior.
    pub fn transition_motion_to_state_with_dimensions(&mut self, id: &str, destination: &str, width: i32, height: i32, milliseconds: i32) -> bool {
        let current_state = if self.motion_set_animations.get(id).is_some_and(|animation| animation.listener_progress > 0.0) {
            None
        } else {
            self.motion_graph_current_state(id)
        };
        if current_state.is_some_and(|current| self.motion_inserted_set_bases.keys().any(|&(owner, name)| owner == id && name == current))
            && let Some((owner, (edges, _))) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active)))
            && let Some(sets) = self.motion_responsive_tag_sets.get(&(owner, destination))
        {
            let variants = edges.iter().find_map(|edge| {
                if edge.start_state == destination && !edge.start_variants.is_empty() { Some(edge.start_variants) }
                else if edge.end_state == destination && !edge.end_variants.is_empty() { Some(edge.end_variants) }
                else { None }
            }).unwrap_or(&[]);
            let density = self.dp(1.0);
            let font_scale = self.effective_font_scale();
            let units = self.motion_variant_units.get(&(owner, destination));
            let slot = if width == -1 || height == -1 { 0 } else {
                variants.iter().enumerate().rfind(|(index, variant)| variant.matches(
                    width as f32 / density, height as f32 / density,
                    units.and_then(|units| units.get(*index)).copied().unwrap_or_default(), density, font_scale,
                )).map_or(0, |(index, _)| index + 1)
            };
            let Some(&target) = sets.get(slot) else { return false; };
            return self.transition_motion_to_state_with_duration(owner, target, milliseconds);
        }
        if current_state.is_none()
            && self.motion_set_animations.contains_key(id)
            && let Some((owner, (edges, _))) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active)))
            && let Some(sets) = self.motion_responsive_tag_sets.get(&(owner, destination))
        {
            let variants = edges.iter().find_map(|edge| {
                if edge.start_state == destination && !edge.start_variants.is_empty() { Some(edge.start_variants) }
                else if edge.end_state == destination && !edge.end_variants.is_empty() { Some(edge.end_variants) }
                else { None }
            }).unwrap_or(&[]);
            let density = self.dp(1.0);
            let font_scale = self.effective_font_scale();
            let units = self.motion_variant_units.get(&(owner, destination));
            let slot = if width == -1 || height == -1 { 0 } else {
                variants.iter().enumerate().rfind(|(index, variant)| variant.matches(
                    width as f32 / density, height as f32 / density,
                    units.and_then(|units| units.get(*index)).copied().unwrap_or_default(), density, font_scale,
                )).map_or(0, |(index, _)| index + 1)
            };
            let Some(&target) = sets.get(slot) else { return false; };
            return self.transition_motion_to_state_with_duration(owner, target, milliseconds);
        }
        if let Some(current) = current_state
            && let Some((owner, (edges, _))) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active)))
            && let Some(sets) = self.motion_responsive_tag_sets.get(&(owner, destination))
            && let Some(current_slot) = sets.iter().position(|set| *set == current)
        {
            if width == -1 || height == -1 { return true; }
            let variants = edges.iter().find_map(|edge| {
                if edge.start_state == destination { Some(edge.start_variants) }
                else if edge.end_state == destination { Some(edge.end_variants) }
                else { None }
            }).unwrap_or(&[]);
            let density = self.dp(1.0);
            let font_scale = self.effective_font_scale();
            let units = self.motion_variant_units.get(&(owner, destination));
            let matches = |index: usize, variant: &MotionStateVariant| variant.matches(width as f32 / density, height as f32 / density,
                units.and_then(|units| units.get(index)).copied().unwrap_or_default(), density, font_scale);
            let target = if current_slot != 0 && variants.get(current_slot - 1).is_some_and(|variant| matches(current_slot - 1, variant)) {
                current_slot
            } else {
                variants.iter().enumerate().rfind(|(index, variant)| matches(*index, variant)).map_or(0, |(index, _)| index + 1)
            };
            let Some(&target) = sets.get(target) else { return false; };
            if target == current { return true; }
            return self.transition_motion_to_state_with_duration(id, target, milliseconds);
        }
        if current_state == Some(destination) && (width == -1 || height == -1) {
            return true;
        }
        if current_state == Some(destination) && width != -1 && height != -1 {
            let Some((owner, (edges, active))) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else { return false; };
            let edge = edges[active];
            let is_end = edge.end_state == destination;
            let variants = if is_end { edge.end_variants } else { edge.start_variants };
            let current = self.motion_playback.get(id).map_or(0, |playback| if is_end { playback.responsive_slots.1 } else { playback.responsive_slots.0 });
            let density = self.dp(1.0);
            let font_scale = self.effective_font_scale();
            let units = self.motion_variant_units.get(&(owner, destination));
            let matches = |index: usize, variant: &MotionStateVariant| variant.matches(width as f32 / density, height as f32 / density,
                units.and_then(|units| units.get(index)).copied().unwrap_or_default(), density, font_scale);
            let target = if current != 0 && variants.get(current - 1).is_some_and(|variant| matches(current - 1, variant)) {
                current
            } else {
                variants.iter().enumerate().rfind(|(index, variant)| matches(*index, variant)).map_or(0, |(index, _)| index + 1)
            };
            if target == current { return true; }
            let Some(sets) = self.motion_responsive_tag_sets.get(&(owner, destination)) else { return false; };
            let (Some(&from), Some(&to)) = (sets.get(current), sets.get(target)) else { return false; };
            let Some(next) = edges.iter().position(|edge| edge.start_state == from && edge.end_state == to) else { return false; };
            self.activate_motion_transition(owner, next, 0.0);
            self.play_motion(owner, true);
            if milliseconds > 0 {
                self.motion_playback.entry(owner).or_default().transition_duration_override = Some(f64::from(milliseconds) / 1000.0);
            }
            return true;
        }
        if !self.transition_motion_to_state_with_duration(id, destination, milliseconds) {
            return false;
        }
        let (id, (edges, active)) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active))).unwrap();
        let edge = edges[active];
        let is_end = edge.end_state == destination;
        let variants = if is_end { edge.end_variants } else { edge.start_variants };
        if variants.is_empty() { return true; }
        let density = self.dp(1.0);
        let font_scale = self.effective_font_scale();
        let units = self.motion_variant_units.get(&(id, if is_end { edge.end_state } else { edge.start_state }));
        let slot = if width == -1 || height == -1 { 0 } else {
            variants.iter().enumerate().rfind(|(index, variant)| variant.matches(
                width as f32 / density, height as f32 / density,
                units.and_then(|units| units.get(*index)).copied().unwrap_or_default(), density, font_scale,
            )).map_or(0, |(index, _)| index + 1)
        };
        self.motion_playback.entry(id).or_default().responsive_slot_override = Some((is_end, slot));
        true
    }

    /// Mirror MotionLayout's scheduleTransitionTo: queue from a constraint state,
    /// or route immediately when the current position is between states.
    pub fn schedule_motion_transition_to(&mut self, id: &str, destination: &str) -> bool {
        let Some((id, (edges, _))) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else {
            return false;
        };
        let destination = edges
            .iter()
            .flat_map(|edge| [edge.start_state, edge.end_state])
            .find(|name| *name == destination)
            .or_else(|| self.motion_inserted_set_bases.keys().find_map(|&(owner, name)|
                (owner == id && name == destination).then_some(name)));
        let Some(destination) = destination else {
            return false;
        };
        if self.motion_set_animations.get(id).is_some_and(|animation| animation.listener_progress > 0.0) {
            return self.transition_motion_to_state(id, destination);
        }
        if self.motion_graph_current_state(id).is_none() {
            return self.transition_motion_to_state(id, destination);
        }
        self.motion_schedules
            .entry(id)
            .or_default()
            .push_back(destination);
        true
    }

    fn motion_auto_candidate(&self, id: &str) -> Option<(usize, f32, f32, bool)> {
        let (edges, active) = self.motion_transitions.get(id)?;
        let playback = self.motion_playback.get(id)?;
        if playback.auto_disabled
            || playback.auto_touch
            || playback.target.is_some()
            || playback.instant_auto_hops
                >= edges
                    .iter()
                    .filter(|edge| {
                        !matches!(edge.scene.auto_transition, MotionAutoTransition::None)
                    })
                    .count()
        {
            return None;
        }
        let current = self.motion_graph_current_state(id)?;
        edges.iter().enumerate().find_map(|(index, edge)| {
            if index == *active && self.motion_dynamic_starts.contains_key(id) { return None; }
            if index == *active && edge.disable_intra_auto {
                return None;
            }
            let initial = if edge.start_state == current {
                0.0
            } else if edge.end_state == current {
                1.0
            } else {
                return None;
            };
            let (destination, jump) = edge.scene.auto_transition.at_endpoint(initial)?;
            Some((index, initial, destination, jump))
        })
    }

    pub(super) fn prepare_motion_frame(&mut self, id: &str, bounds: Rect, frame: &mut Frame<'_>) {
        let Some((id, (edges, active))) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else {
            return;
        };
        if self.motion_set_animations.contains_key(id) {
            return;
        }
        let playback = self.motion_playback.entry(id).or_default();
        if !playback.interaction_disabled && frame.input.pressed && frame.pointer_in(bounds) {
            playback.auto_touch = true;
        }
        if !playback.interaction_disabled
            && (frame.input.released || frame.input.cancelled || frame.input.blurred)
        {
            playback.auto_touch = false;
            // Give the ending gesture priority over automatic transitions.
            return;
        }
        if playback.target.is_none()
            && (playback.progress <= 0.0 || playback.progress >= 1.0)
            && std::mem::take(&mut playback.schedule_ready)
        {
            let destination = self
                .motion_schedules
                .get_mut(id)
                .and_then(|queue| queue.pop_front());
            if let Some(destination) = destination
                && self.motion_graph_current_state(id) != Some(destination)
                && self.transition_motion_to_state(id, destination)
            {
                return;
            }
        }
        let Some((index, initial, destination, jump)) = self.motion_auto_candidate(id) else {
            return;
        };
        // Nested pre-scroll does not set AndroidX's touch-processing guard.
        // Once an auto edge takes over, discard the previous wheel release sample.
        self.motion_playback.entry(id).or_default().nested_scroll = None;
        let edge = edges[index];
        if index != active {
            let hops = self.motion_playback.get(id).map_or(0, |p| p.instant_auto_hops);
            self.activate_motion_transition(id, index, initial);
            self.motion_playback.entry(id).or_default().instant_auto_hops = hops;
        }
        let duration = self
            .motion_transition_duration(id)
            .unwrap_or(edge.scene.duration);
        let playback = self.motion_playback.entry(id).or_default();
        playback.reported_target = None;
        playback.transition_duration_override = None;
        if jump || frame.reduced_motion() || duration <= 0.0 {
            playback.progress = destination;
            playback.target = None;
            playback.release_profile = None;
            playback.last_tick = None;
            playback.instant_auto_hops += 1;
        } else {
            playback.progress = initial;
            playback.last_progress_interpolator = Some(edge.scene.easing);
            playback.target = Some(destination);
            playback.last_tick = Some(frame.time());
            playback.instant_auto_hops = 0;
        }
        frame.wake_at(frame.time() + 1.0 / 60.0);
    }

    pub(super) fn select_motion_swipe_edge(
        &mut self,
        node: &Node,
        bounds: Rect,
        frame: &Frame<'_>,
    ) {
        let input = frame.input;
        if input.pressed || input.released || input.cancelled || input.blurred {
            return;
        }
        let Some((id, (edges, active))) = self.motion_transitions.get_key_value(node.id).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else {
            return;
        };
        let Some(playback) = self.motion_playback.get(id) else {
            return;
        };
        let (Some(drag), Some(point), Some(current)) =
            (playback.drag, input.pointer, self.motion_graph_current_state(id))
        else {
            return;
        };
        if drag.claimed
            || drag.nested_child.is_some()
            || playback.target.is_some()
            || point == drag.point
        {
            return;
        }
        let rtl = match node.layout_direction {
            1 => false,
            2 => true,
            _ => self.rtl,
        };
        let [left, top, right, bottom] = node.resolved_padding(self);
        let inner = Rect {
            x: bounds.x + left,
            y: bounds.y + top,
            width: (bounds.width - left - right).max(0.0),
            height: (bounds.height - top - bottom).max(0.0),
        };
        let positions = std::cell::OnceCell::new();
        let phased_endpoints = std::cell::OnceCell::new();
        let edits = self.motion_runtime_endpoints(id);
        let at_end = playback.progress == 1.0;
        let endpoint = if playback.progress == 1.0 {
            self.motion_scenes[id].end
        } else {
            node
        };
        let children = edits[usize::from(at_end)]
            .as_deref()
            .unwrap_or(endpoint.children);
        let edge = self.motion_transitions[id].0[self.motion_transitions[id].1];
        let biases = self.motion_set_bias_values(id, if at_end { edge.end_state } else { edge.start_state });
        let percents = self.motion_set_percent_values(id, if at_end { edge.end_state } else { edge.start_state });
        let ratios = self.motion_set_ratio_values(id, if at_end { edge.end_state } else { edge.start_state });
        let sizes = self.motion_set_size_values(id, if at_end { edge.end_state } else { edge.start_state });
        let rect_for = |child_id| {
            let Some(index) = children.iter().position(|child| child.id == child_id) else {
                return (self.motion_descendant_roots.get(id) == Some(&bounds))
                    .then(|| self.motion_descendant_bounds.get(&(id, child_id)).copied()).flatten();
            };
            // AndroidX checks the view's laid-out bounds. The last rendered
            // rectangle includes phased quantization and independent motion.
            if let Some(sample) = self.motion_layout_derivatives.get(&(id, child_id))
                .map(|entry| entry.rendered).filter(|sample| sample.parent == inner)
            {
                return Some(sample.rect);
            }
            let scene = self.motion_scenes[id];
            let quantizer_override = self.motion_quantizer_override(id);
            let quantizers = quantizer_override.as_deref().unwrap_or(scene.quantizers);
            if quantizers.iter().any(|entry| entry.target == child_id)
                || scene.position_tracks.iter().any(|track| track.target == child_id) {
                let start_children = edits[0].as_deref().unwrap_or(node.children);
                let end_children = edits[1].as_deref().unwrap_or(scene.end.children);
                let (starts, ends) = phased_endpoints.get_or_init(|| {
                    let solve = |children, name| {
                        let biases = self.motion_set_bias_values(id, name);
                        let percents = self.motion_set_percent_values(id, name);
                        let ratios = self.motion_set_ratio_values(id, name);
                        let sizes = self.motion_set_size_values(id, name);
                        constraint_positions_for_children_with_overrides(
                            children, view_id(node.id), inner, self, frame.ui.text_metrics,
                            false, false, Some(&biases), Some(&percents), Some(&ratios), Some(&sizes),
                        )
                    };
                    (solve(start_children, edge.start_state), solve(end_children, edge.end_state))
                });
                let index = start_children.iter().position(|child| child.id == child_id)?;
                let start_sizes = self.motion_set_size_values(id, edge.start_state);
                let end_sizes = self.motion_set_size_values(id, edge.end_state);
                let arc_override = self.motion_child_arc_override(id);
                let relative_override = self.motion_relative_override(id);
                let geometry = MotionGeometry { scene, quantizers, child_path_arcs: arc_override.as_deref().unwrap_or(scene.child_path_arcs),
                    relative_targets: relative_override.as_deref().unwrap_or(scene.relative_targets), position_tracks: scene.position_tracks,
                    source_position_tracks: self.motion_transitions.get(id).and_then(|(edges, active)| self.motion_inserted_edge_source_config.get(&(id, *active))
                        .or_else(|| self.motion_runtime_set_source_config.get(&(id, edges[*active].start_state)))).map(|config| config.position_tracks.as_ref()),
                    owner: id, selected_keys: &self.motion_position_selected_keys, selected_fits: &self.motion_position_selected_fits,
                    children: start_children, end_children, start_sizes: &start_sizes, end_sizes: &end_sizes, starts, ends, bounds: inner };
                let position = geometry.child_progress(index, playback.progress, true);
                return Some(geometry.position(index, position, start_children.len()));
            }
            let positions = positions.get_or_init(|| {
                constraint_positions_for_children_with_overrides(
                    children,
                    view_id(node.id),
                    inner,
                    self,
                    frame.ui.text_metrics,
                    false,
                    false,
                    Some(&biases),
                    Some(&percents),
                    Some(&ratios),
                    Some(&sizes),
                )
            });
            positions.get(index).copied()
        };
        let mut best = None;
        let mut best_score = 0.0;
        // Keep the explicit selection on ties, then use XML order.
        for index in
            std::iter::once(active).chain((0..edges.len()).filter(|&index| index != active))
        {
            let edge = edges[index];
            if index == active && self.motion_dynamic_starts.contains_key(id) { continue; }
            if !self.motion_edge_enabled(id, edge) {
                continue;
            }
            let Some(swipe) = edge.scene.swipe else {
                continue;
            };
            let reverse = edge.end_state == current;
            if !reverse && edge.start_state != current {
                continue;
            }
            if [swipe.region, swipe.bounds]
                .into_iter()
                .flatten()
                .any(|target| if target == id { !self.motion_root_swipe_contains(id, bounds, drag.point) }
                else if children.iter().any(|child| child.id == target) {
                    !rect_for(target).is_some_and(|rect| rect.contains(drag.point))
                } else { !self.motion_descendant_contains(id, target, drag.point) })
            {
                continue;
            }
            let (axis, sign) = swipe.direction.axis_and_sign(rtl);
            let displacement = if swipe.direction.rotates() {
                let center = swipe
                    .rotation_center
                    .or_else(|| {
                        self.motion_relative_override(id).as_deref().unwrap_or(edge.scene.relative_targets)
                            .iter()
                            .find_map(|&(child, center)| {
                                (Some(child) == swipe.anchor).then_some(center)
                            })
                    })
                    .and_then(|center| {
                        if center == id {
                            self.motion_collision_bounds.get(&(id, center)).map(|(local, _, _)|
                                Rect { x: bounds.x + local.x, y: bounds.y + local.y, ..*local })
                        } else if children.iter().any(|child| child.id == center) { rect_for(center) }
                        else { self.motion_collision_bounds.get(&(id, center)).map(|(local, _, _)|
                            Rect { x: bounds.x + local.x, y: bounds.y + local.y, ..*local }) }
                    })
                    .unwrap_or(bounds);
                let center = [
                    center.x + center.width * 0.5,
                    center.y + center.height * 0.5,
                ];
                let (Some(end), Some(start)) = (
                    pointer_angle(point, center),
                    pointer_angle(drag.point, center),
                ) else {
                    continue;
                };
                let angle = shortest_angle(end, start);
                if angle.abs() <= 0.01_f32.to_radians() {
                    continue;
                }
                let x = drag.point[0] - center[0];
                let y = drag.point[1] - center[1];
                let distance =
                    (x * (point[1] - drag.point[1]) - y * (point[0] - drag.point[0])) / x.hypot(y);
                if index != active && distance.abs() <= self.dp(swipe.threshold) {
                    continue;
                }
                distance
            } else {
                let distance = point[axis] - drag.point[axis];
                if distance.abs() <= self.dp(swipe.threshold) {
                    continue;
                }
                distance
            };
            let score = displacement * sign * if reverse { -1.0 } else { 1.1 };
            if score > best_score {
                best = Some((index, reverse));
                best_score = score;
            }
        }
        if let Some((index, reverse)) = best {
            if index != active {
                self.activate_motion_transition(id, index, if reverse { 1.0 } else { 0.0 });
            }
            self.motion_playback.entry(id).or_default().drag = Some(MotionDrag {
                eligible: true,
                ..drag
            });
        }
    }

    /// Keep a nested MotionLayout's touch stream out of the parent when the
    /// nested scene accepts the initial down within its bounds.
    pub(super) fn motion_nested_child_owns_gesture(&mut self, node: &'static Node, frame: &Frame<'_>) -> bool {
        let Some((&owner, _)) = self.motion_scenes.get_key_value(node.id) else { return false };
        if frame.input.pressed {
            self.motion_nested_gesture_owner.remove(owner);
            if let Some(point) = frame.input.pointer {
                fn find_nested(nodes: &'static [Node], state: &LayoutState, owner: &str, point: [f32; 2]) -> Option<&'static str> {
                    for child in nodes.iter().rev() {
                        if child.effective_visibility(state) != Visibility::Visible { continue; }
                        if state.motion_interaction_enabled(child.id) == Some(true)
                            && state.motion_transitions.get(child.id).is_none_or(|(edges, active)|
                                state.motion_edge_enabled(child.id, edges[*active])
                                    && !state.motion_intercept_touch_flags.contains(&(child.id, *active)))
                            && state.motion_descendant_contains(owner, child.id, point)
                            && (state.effective_motion_scene(child.id).and_then(|scene| scene.swipe).is_some()
                                || state.motion_transitions.get(child.id).is_some_and(|(edges, _)|
                                    edges.iter().any(|edge| edge.scene.swipe.is_some()))) {
                            return Some(child.id);
                        }
                        if let Some(id) = find_nested(child.children, state, owner, point) { return Some(id); }
                    }
                    None
                }
                if let Some(child) = find_nested(node.children, self, owner, point) {
                    self.motion_nested_gesture_owner.insert(owner, child);
                }
            }
        }
        let owned = self.motion_nested_gesture_owner.contains_key(owner);
        if frame.input.released || frame.input.cancelled || frame.input.blurred {
            self.motion_nested_gesture_owner.remove(owner);
        }
        owned
    }

    /// A nested flagged scene without a touch region returns false on down.
    /// Its ordinary parent then does not dispatch subsequent events to it.
    pub(super) fn motion_nested_declines_touch(&mut self, id: &'static str, bounds: Rect, frame: &Frame<'_>, child_owns: bool) -> bool {
        if frame.input.pressed {
            self.motion_declined_touch.remove(id);
            let flagged = self.motion_transitions.get(id).is_some_and(|(edges, active)|
                self.motion_edge_enabled(id, edges[*active])
                    && self.motion_intercept_touch_flags.contains(&(id, *active)));
            if !child_owns && flagged && self.motion_interaction_enabled(id) == Some(true)
                && frame.pointer_in(bounds)
                && self.effective_motion_scene(id).and_then(|scene| scene.swipe).is_some_and(|swipe| swipe.region.is_none()) {
                self.motion_declined_touch.insert(id);
            }
        }
        let declined = self.motion_declined_touch.contains(id);
        if frame.input.released || frame.input.cancelled || frame.input.blurred {
            self.motion_declined_touch.remove(id);
            if declined && let Some(playback) = self.motion_playback.get_mut(id) { playback.drag = None; }
        }
        declined
    }

    fn release_motion_swipe(
        &mut self,
        id: &'static str,
        swipe: MotionSwipe,
        progress: f32,
        velocity: f32,
        now: f64,
        adjust_never_velocity: bool,
    ) {
        let velocity_scale = if swipe.direction.rotates() { 3.0 } else { 1.0 };
        let projected = progress + if swipe.direction.rotates() { 3.0 * velocity } else { velocity / 3.0 };
        if matches!(projected, 0.0 | 1.0) {
            return;
        }
        // TouchResponse passes its projected nearest endpoint to touchAnimateTo.
        // AndroidX returns before applying the release-mode override when that
        // endpoint is already the current position.
        let projected_target = if projected < 0.5 { 0.0 } else { 1.0 };
        if progress == projected_target {
            return;
        }
        let deceleration = MotionDeceleration {
            origin: progress,
            velocity: velocity * velocity_scale,
            acceleration: swipe.max_acceleration,
            started: now,
        };
        let stop = deceleration.stop_position();
        use MotionSwipeRelease::*;
        let goal = match swipe.release {
            Stop => None,
            Start | NeverToEnd => Some(0.0),
            End | NeverToStart => Some(1.0),
            Decelerate | DecelerateAndComplete
                if swipe.release == Decelerate || !(0.0..=1.0).contains(&stop) =>
            {
                let playback = self.motion_playback.entry(id).or_default();
                playback.touch_interpolator_active = true;
                playback.release_interpolator_velocity = None;
                playback.reported_target = Some(projected_target);
                playback.target = Some(stop);
                playback.release_profile = Some(MotionReleaseProfile::Decelerate(deceleration));
                playback.retained_touch_profile = playback.release_profile;
                None
            }
            Auto | DecelerateAndComplete => Some(projected_target),
            _ => None,
        };
        if let Some(target) = goal {
            let mut release = deceleration;
            if adjust_never_velocity && swipe.release == NeverToStart && progress + velocity < 0.0 {
                release.velocity = velocity.abs() * velocity_scale;
            } else if adjust_never_velocity && swipe.release == NeverToEnd && progress + velocity > 1.0 {
                release.velocity = -velocity.abs() * velocity_scale;
            }
            let duration = self.motion_transition_duration(id).unwrap_or_default() as f32;
            let playback = self.motion_playback.entry(id).or_default();
            playback.touch_interpolator_active = true;
            playback.release_interpolator_velocity = None;
            playback.reported_target = None;
            playback.target = Some(target);
            playback.retained_spring_target = Some(target);
            playback.release_profile = Some(match swipe.spring {
                Some(config) if swipe.release != DecelerateAndComplete && progress != target => {
                    MotionReleaseProfile::Spring(MotionSpring {
                        config,
                        position: progress,
                        velocity: playback.spring_velocity,
                        started: now,
                        last_elapsed: 0.0,
                    })
                }
                _ => MotionReleaseProfile::Complete(MotionCompletion::new(
                    release,
                    target,
                    duration,
                    swipe.max_velocity,
                    playback.stoplogic_stage3_end,
                )),
            });
            if let Some(MotionReleaseProfile::Complete(profile)) = playback.release_profile {
                playback.stoplogic_stage3_end = profile.stage3_end;
            }
            playback.retained_touch_profile = playback.release_profile;
        }
    }

    pub(super) fn handle_motion_swipe(
        &mut self,
        node: &Node,
        bounds: Rect,
        frame: &mut Frame<'_>,
    ) -> bool {
        if self.motion_interaction_enabled(node.id) != Some(true) {
            return false;
        }
        let Some(scene) = self.effective_motion_scene(node.id) else {
            return false;
        };
        let swipe = scene.swipe.filter(|_| {
            !self
                .motion_transitions
                .get(node.id)
                .is_some_and(|(edges, active)| !self.motion_edge_enabled(node.id, edges[*active]))
        });
        if self.motion_set_animations.contains_key(node.id) {
            return false;
        }
        let input = frame.input;
        let now = frame.time();
        let playback = self.motion_playback.entry(node.id).or_default();
        if input.cancelled || input.blurred {
            playback.nested_scroll = None;
            return playback.drag.take().is_some_and(|drag| drag.claimed);
        }
        let progress_is_interpolated = playback.progress_is_interpolated;
        let progress = playback.progress;
        let old_drag = playback.drag;
        let nested = playback.nested_scroll;
        let rtl = match node.layout_direction {
            1 => false,
            2 => true,
            _ => self.rtl,
        };
        let edits = self.motion_runtime_endpoints(node.id);
        let start_children = edits[0].as_deref().unwrap_or(node.children);
        let end_children = edits[1].as_deref().unwrap_or(scene.end.children);
        let (start_biases, end_biases) = self.motion_transitions.get(node.id).map_or_else(
            || (HashMap::new(), HashMap::new()), |(edges, active)| {
                let edge = edges[*active];
                (self.motion_set_bias_values(node.id, edge.start_state), self.motion_set_bias_values(node.id, edge.end_state))
            });
        let (start_percents, end_percents) = self.motion_transitions.get(node.id).map_or_else(
            || (HashMap::new(), HashMap::new()), |(edges, active)| {
                let edge = edges[*active];
                (self.motion_set_percent_values(node.id, edge.start_state), self.motion_set_percent_values(node.id, edge.end_state))
            });
        let (start_ratios, end_ratios) = self.motion_transitions.get(node.id).map_or_else(
            || (HashMap::new(), HashMap::new()), |(edges, active)| {
                let edge = edges[*active];
                (self.motion_set_ratio_values(node.id, edge.start_state), self.motion_set_ratio_values(node.id, edge.end_state))
            });
        let (start_sizes, end_sizes) = self.motion_transitions.get(node.id).map_or_else(
            || (HashMap::new(), HashMap::new()), |(edges, active)| {
                let edge = edges[*active];
                (self.motion_set_size_values(node.id, edge.start_state), self.motion_set_size_values(node.id, edge.end_state))
            });
        let endpoints = std::cell::OnceCell::new();
        let sample_geometry = |progress: f32, target: &str, anchor_derivative: bool| {
            let Some(index) = node.children.iter().position(|child| child.id == target) else {
                return (self.motion_descendant_roots.get(node.id) == Some(&bounds))
                    .then(|| self.motion_descendant_bounds.get(&(node.id, target)).copied()).flatten();
            };
            let (inner, starts, ends) = endpoints.get_or_init(|| {
                let [left, top, right, bottom] = node.resolved_padding(self);
                let inner = Rect {
                    x: bounds.x + left,
                    y: bounds.y + top,
                    width: (bounds.width - left - right).max(0.0),
                    height: (bounds.height - top - bottom).max(0.0),
                };
                let active = self.motion_transitions.get(node.id).map(|(_, active)| *active);
                let variants = self.motion_playback.get(node.id).map_or((0, 0), |playback| playback.responsive_slots);
                let measure_dirty = self.motion_wrap_available.borrow().iter().any(|((owner, _), (_, dirty))| *owner == node.id && *dirty);
                if progress > 0.0 && progress < 1.0
                    && let Some(cache) = self.motion_layout_bounds_cache.get(node.id).filter(|cache|
                        !measure_dirty && cache.bounds == inner && cache.parent == view_id(node.id) && cache.edge == active
                            && cache.variants == variants && cache.density == self.density
                            && cache.font_scale == self.font_scale && cache.metrics == frame.ui.text_metrics
                            && cache.rtl == self.rtl && !cache.measure_during_transition && cache.starts.len() == start_children.len()
                            && cache.ends.len() == end_children.len())
                {
                    return (inner, cache.starts.clone(), cache.ends.clone());
                }
                let solve = |endpoint, biases, percents, ratios, sizes| {
                    constraint_positions_for_children_with_overrides(
                        endpoint,
                        view_id(node.id),
                        inner,
                        self,
                        frame.ui.text_metrics,
                        false,
                        false,
                        Some(biases),
                        Some(percents),
                        Some(ratios),
                        Some(sizes),
                    )
                };
                (inner, solve(start_children, &start_biases, &start_percents, &start_ratios, &start_sizes), solve(end_children, &end_biases, &end_percents, &end_ratios, &end_sizes))
            });
            let eased = if progress_is_interpolated || anchor_derivative {
                progress
            } else {
                scene.easing.sample(progress)
            };
            let mut positions = vec![eased; node.children.len()];
            if !anchor_derivative && progress > 0.0 && progress < 1.0 {
                stagger_progress(scene, self.motion_stagger_override(node.id).as_deref(), ends, &mut positions);
            }
            let quantizer_override = self.motion_quantizer_override(node.id);
            let quantizers = quantizer_override.as_deref().unwrap_or(scene.quantizers);
            let arc_override = self.motion_child_arc_override(node.id);
            let relative_override = self.motion_relative_override(node.id);
            let geometry = MotionGeometry {
                scene,
                quantizers,
                child_path_arcs: arc_override.as_deref().unwrap_or(scene.child_path_arcs),
                relative_targets: relative_override.as_deref().unwrap_or(scene.relative_targets),
                position_tracks: scene.position_tracks,
                source_position_tracks: self.motion_transitions.get(node.id).and_then(|(edges, active)| self.motion_inserted_edge_source_config.get(&(node.id, *active))
                    .or_else(|| self.motion_runtime_set_source_config.get(&(node.id, edges[*active].start_state)))).map(|config| config.position_tracks.as_ref()),
                owner: node.id,
                selected_keys: &self.motion_position_selected_keys,
                selected_fits: &self.motion_position_selected_fits,
                children: start_children,
                end_children,
                start_sizes: &start_sizes,
                end_sizes: &end_sizes,
                starts,
                ends,
                bounds: *inner,
            };
            if !anchor_derivative && matches!(progress, 0.0 | 1.0)
                && !quantizers.iter().any(|entry| entry.target == target)
                && !scene.position_tracks.iter().any(|track| track.target == target)
            {
                return Some(if progress == 0.0 { starts[index] } else { ends[index] });
            }
            let t = geometry.child_progress(index, positions[index], !anchor_derivative);
            Some(geometry.position(index, t, node.children.len()))
        };

        let scroll_child = |swipe: MotionSwipe, pointer| {
            let (axis, _) = swipe.direction.axis_and_sign(rtl);
            if swipe.direction.rotates() {
                return None;
            }
            motion_scroll_descendant(node.children, self, axis, swipe.region, pointer,
                &|target, point| if node.children.iter().any(|child| child.id == target) {
                    sample_geometry(progress, target, false).is_some_and(|rect| rect.contains(point))
                } else { self.motion_descendant_contains(node.id, target, point) })
        };
        let scroll_max = |child: &Node, axis: usize, progress: f32| {
            if matches!(child.kind, Kind::ListView | Kind::GridView | Kind::ExpandableListView) {
                return self.motion_descendant_scroll_limits.get(&(node.id, view_id(child.id))).copied().unwrap_or(0.0);
            }
            let (Some(rect), Some(content)) =
                (sample_geometry(progress, child.id, false), child.children.first())
            else {
                return 0.0;
            };
            if content.effective_visibility(self) == Visibility::Gone {
                return 0.0;
            }
            let [left, top, right, bottom] = child.resolved_padding(self);
            let margin = content.resolved_margin(self);
            let width = (rect.width - left - right - margin[0] - margin[2]).max(0.0);
            let length = content.layout_intrinsic(
                axis == 0,
                self,
                width,
                frame.ui.text_metrics,
                child_view_id(view_id(child.id), 0, content),
            );
            let (margins, viewport) = if axis == 0 {
                (margin[0] + margin[2] + left + right, rect.width)
            } else {
                (margin[1] + margin[3] + top + bottom, rect.height)
            };
            (length + margins - viewport).max(0.0)
        };
        let scroll_capacity = |child: &Node, direction: f32, axis: usize, progress: f32| {
            let max = scroll_max(child, axis, progress);
            let offset = self.offsets.get(child.id).copied().unwrap_or_default().clamp(0.0, max);
            if direction < 0.0 {
                offset
            } else if direction > 0.0 {
                (max - offset).max(0.0)
            } else {
                0.0
            }
        };
        let scroll = swipe
            .filter(|swipe| swipe.nested_scroll_flags & 2 == 0)
            .and_then(|swipe| {
                let (axis, _) = swipe.direction.axis_and_sign(rtl);
                let pointer = input.pointer?;
                if input.scroll[axis] == 0.0 || !frame.pointer_in(bounds) {
                    return None;
                }
                let child = scroll_child(swipe, pointer)?;
                if axis == 1 && swipe.move_when_scroll_at_top && matches!(progress, 0.0 | 1.0) {
                    let direction = if swipe.nested_scroll_flags & 4 != 0 {
                        input.scroll[1]
                    } else {
                        -1.0
                    };
                    if scroll_capacity(child, direction, axis, progress) > 0.0 {
                        return None;
                    }
                }
                Some(input.scroll[axis])
            });
        if input.pressed {
            let drag = input
                .pointer
                .filter(|_| frame.pointer_in(bounds))
                .map(|point| MotionDrag {
                    point,
                    time: now,
                    pointer_velocity: 0.0,
                    claimed: false,
                    nested_child: (input.pointer_kind == crate::PointerKind::Touch)
                        .then(|| {
                            swipe
                                .and_then(|swipe| scroll_child(swipe, point))
                                .map(|child| child.id)
                        })
                        .flatten(),
                    eligible: swipe.is_some_and(|swipe| {
                        [swipe.region, swipe.bounds]
                            .into_iter()
                            .flatten()
                            .all(|target| {
                                if target == node.id { self.motion_root_swipe_contains(node.id, bounds, point) }
                                else if node.children.iter().any(|child| child.id == target) {
                                    sample_geometry(progress, target, false).is_some_and(|rect| rect.contains(point))
                                } else { self.motion_descendant_contains(node.id, target, point) }
                            })
                    }),
                });
            let playback = self.motion_playback.entry(node.id).or_default();
            playback.drag = if input.released { None } else { drag };
            playback.nested_scroll = None;
            return false;
        }
        if let Some((last, velocity)) = nested
            && scroll.is_none()
            && now >= last + NESTED_SCROLL_IDLE
        {
            self.motion_playback
                .entry(node.id)
                .or_default()
                .nested_scroll = None;
            if let Some(swipe) = swipe {
                self.release_motion_swipe(node.id, swipe, progress, velocity, now, false);
            }
            return false;
        }
        let drag = if scroll.is_some() {
            input.pointer.map(|point| MotionDrag {
                point,
                time: nested.map_or(now, |(last, _)| last),
                pointer_velocity: 0.0,
                claimed: true,
                eligible: true,
                nested_child: None,
            })
        } else {
            old_drag.filter(|drag| drag.eligible)
        };
        let (Some(mut drag), Some(swipe)) = (drag, swipe) else {
            if input.released {
                self.motion_playback.entry(node.id).or_default().drag = None;
            }
            return false;
        };
        let (axis, sign) = swipe.direction.axis_and_sign(rtl);
        let rotates = swipe.direction.rotates();
        let rotation_center = swipe.rotation_center.or_else(|| {
            self.motion_relative_override(node.id).as_deref().unwrap_or(scene.relative_targets)
                .iter()
                .find_map(|&(child, center)| (Some(child) == swipe.anchor).then_some(center))
        });
        let center_at = |progress| {
            let rect = rotation_center
                .and_then(|center| if center == node.id {
                    self.motion_collision_bounds.get(&(node.id, center)).map(|(local, _, _)|
                        Rect { x: bounds.x + local.x, y: bounds.y + local.y, ..*local })
                } else if node.children.iter().any(|child| child.id == center) {
                    sample_geometry(progress, center, false)
                } else {
                    (self.motion_descendant_roots.get(node.id) == Some(&bounds)).then(||
                        self.motion_collision_bounds.get(&(node.id, center)).map(|(local, _, _)|
                            Rect { x: bounds.x + local.x, y: bounds.y + local.y, ..*local })).flatten()
                })
                .unwrap_or(bounds);
            [rect.x + rect.width * 0.5, rect.y + rect.height * 0.5]
        };
        let anchor_sensitivity = || {
            // AndroidX's controller map contains only direct children. A
            // descendant anchor leaves the derivative at its initial zero.
            if swipe.anchor.is_some_and(|anchor| !node.children.iter().any(|child| child.id == anchor)) {
                return if rotates { swipe.drag_scale / (sign * 0.0) } else { 100.0 };
            }
            let range = swipe
                .anchor
                .and_then(|anchor| {
                    use MotionSwipeSide::*;
                    let side = match swipe.side {
                        Top => [0.5, 0.0],
                        Left => [0.0, 0.5],
                        Right => [1.0, 0.5],
                        Bottom => [0.5, 1.0],
                        Middle => [0.5, 0.5],
                        Start if !rtl => [0.0, 0.5],
                        End if rtl => [0.0, 0.5],
                        Start | End => [1.0, 0.5],
                    };
                    let lo = (progress - 0.001).max(0.0);
                    let hi = (progress + 0.001).min(1.0);
                    let anchor_at = |progress| {
                        let rect = sample_geometry(progress, anchor, !rotates)?;
                        Some([
                            rect.x + side[0] * rect.width,
                            rect.y + side[1] * rect.height,
                        ])
                    };
                    let start = anchor_at(lo)?;
                    let end = anchor_at(hi)?;
                    if rotates {
                        let change = shortest_angle(
                            pointer_angle(end, center_at(hi))?,
                            pointer_angle(start, center_at(lo))?,
                        );
                        let rate = change.abs() / (hi - lo);
                        (rate > 0.001).then_some(rate * sign)
                    } else {
                        Some((end[axis] - start[axis]) / (hi - lo))
                    }
                })
                .unwrap_or_else(|| {
                    sign * if rotates {
                        std::f32::consts::TAU
                    } else {
                        bounds.width.min(bounds.height)
                    }
                });
            if rotates {
                swipe.drag_scale / range
            } else if (range * swipe.drag_scale).abs() < 0.01 {
                100.0
            } else {
                range.recip()
            }
        };
        if input.released {
            let final_delta = input.pointer.map_or(0.0, |point| {
                if rotates {
                    let center = center_at(progress);
                    pointer_angle(point, center)
                        .zip(pointer_angle(drag.point, center))
                        .map_or(0.0, |(end, start)| shortest_angle(end, start))
                } else {
                    point[axis] - drag.point[axis]
                }
            });
            let velocity = if drag.claimed && now - drag.time <= 0.1 {
                let elapsed = now - drag.time;
                let tolerance = if rotates { 0.01_f32.to_radians() } else { 0.01 };
                let pointer_velocity = if elapsed > 0.0 && final_delta.abs() > tolerance {
                    final_delta / elapsed as f32
                } else {
                    drag.pointer_velocity
                };
                pointer_velocity * anchor_sensitivity()
            } else {
                0.0
            };
            self.motion_playback.entry(node.id).or_default().drag = None;
            if drag.claimed {
                self.release_motion_swipe(node.id, swipe, progress, velocity, now, true);
            }
            return drag.claimed;
        }
        let Some(point) = input.pointer else {
            return drag.claimed;
        };
        let measured_fallback = self.motion_measure_swipe_fallback.borrow_mut().remove(node.id)
            .filter(|(time, edge, measured_progress, measured_pointer, _, _, _)|
                *time == now && self.motion_transitions.get(node.id).is_some_and(|(_, active)| active == edge)
                    && *measured_progress == progress && *measured_pointer == point && rotates && scroll.is_none());
        let mut child_boundary = None;
        if !drag.claimed
            && let Some(child) = drag
                .nested_child
                .and_then(|id| motion_descendant(node.children, id))
        {
            let raw_offset = self.offsets.get(child.id).copied().unwrap_or_default();
            let clamped_offset = raw_offset.clamp(0.0, scroll_max(child, axis, progress));
            if clamped_offset != raw_offset { child_boundary = Some((child.id, clamped_offset)); }
            let delta = point[axis] - drag.point[axis];
            let local_delta = self.motion_descendant_point(node.id, child.id, point, false)
                .zip(self.motion_descendant_point(node.id, child.id, drag.point, false))
                .map_or(delta, |(end, start)| end[axis] - start[axis]);
            let scroll_direction = if axis == 0 && rtl { local_delta } else { -local_delta };
            let priority_direction = if swipe.nested_scroll_flags & 4 != 0 {
                scroll_direction
            } else {
                -1.0
            };
            let capacity = if swipe.move_when_scroll_at_top && matches!(progress, 0.0 | 1.0) {
                scroll_capacity(child, priority_direction, axis, progress)
            } else {
                0.0
            };
            let outward =
                (progress == 0.0 && delta * sign < 0.0) || (progress == 1.0 && delta * sign > 0.0);
            let disabled = swipe.nested_scroll_flags & 2 != 0;
            if !disabled
                && !outward
                && capacity > 0.0
                && scroll_direction.signum() == priority_direction.signum()
                && scroll_direction.abs() > capacity
            {
                let fraction = capacity / scroll_direction.abs();
                for (coordinate, end) in drag.point.iter_mut().zip(point) { *coordinate += (end - *coordinate) * fraction; }
                drag.time += (now - drag.time) * f64::from(fraction);
                drag.claimed = true;
                let offset = if scroll_direction < 0.0 {
                    0.0
                } else {
                    scroll_max(child, axis, progress)
                };
                child_boundary = Some((child.id, offset));
            } else if disabled || capacity > 0.0 || outward {
                if delta != 0.0 {
                    drag.point = point;
                    drag.time = now;
                    self.motion_playback.entry(node.id).or_default().drag = Some(drag);
                }
                return false;
            }
        }
        let (delta, threshold) = if let Some((_, _, _, _, _, delta, _)) = measured_fallback {
            (delta, 0.01_f32.to_radians())
        } else if let Some(scroll) = scroll {
            (scroll, 0.0)
        } else if rotates {
            let center = center_at(progress);
            let (Some(end), Some(start)) = (
                pointer_angle(point, center),
                pointer_angle(drag.point, center),
            ) else {
                drag.point = point;
                drag.time = now;
                drag.pointer_velocity = 0.0;
                self.motion_playback.entry(node.id).or_default().drag = Some(drag);
                return drag.claimed;
            };
            (shortest_angle(end, start), 0.01_f32.to_radians())
        } else {
            (point[axis] - drag.point[axis], self.dp(swipe.threshold))
        };
        if delta == 0.0 || (!drag.claimed && delta.abs() <= threshold) {
            return drag.claimed;
        }
        let progress_per_unit = measured_fallback.map_or_else(anchor_sensitivity, |(_, _, _, _, _, _, sensitivity)| sensitivity);
        let pointer_delta = delta;
        let delta = pointer_delta * progress_per_unit;
        let next = measured_fallback.map_or_else(|| match swipe.release {
            MotionSwipeRelease::NeverToStart => (progress + delta).clamp(0.01, 1.0),
            MotionSwipeRelease::NeverToEnd => (progress + delta).clamp(0.0, 0.99),
            _ => (progress + delta).clamp(0.0, 1.0),
        }, |(_, _, _, _, next, _, _)| next);
        if drag.claimed
            && matches!(next, 0.0 | 1.0)
            && progress + delta != next
            && let Some(child) = drag.nested_child.and_then(|id| motion_descendant(node.children, id))
        {
            let coordinate_sign = if axis == 0 && rtl { -1.0 } else { 1.0 };
            let consumed_fraction = ((next - progress) / delta).clamp(0.0, 1.0);
            let edge_point = std::array::from_fn(|i| drag.point[i] + (point[i] - drag.point[i]) * consumed_fraction);
            let local_edge = self.motion_descendant_point(node.id, child.id, edge_point, false).unwrap_or(edge_point);
            let local_point = self.motion_descendant_point(node.id, child.id, point, false).unwrap_or(point);
            let direction = (local_edge[axis] - local_point[axis]) * coordinate_sign;
            let max_offset = scroll_max(child, axis, next);
            let raw_offset = child_boundary.map_or_else(
                || self.offsets.get(child.id).copied().unwrap_or_default(),
                |(_, offset)| offset,
            );
            let offset = raw_offset.clamp(0.0, max_offset);
            let capacity = if direction < 0.0 {
                offset
            } else {
                max_offset - offset
            };
            if direction != 0.0 && capacity > 0.0 {
                if child_boundary.is_some() || offset != raw_offset {
                    self.offsets.insert(child.id.to_owned(), offset);
                }
                if next != progress {
                    self.seek_motion_progress(node.id, next, true);
                }
                frame.resume_scroll_drag(
                    view_id(child.id),
                    local_edge[axis] * coordinate_sign,
                    drag.time + (now - drag.time) * f64::from(consumed_fraction),
                    offset,
                );
                drag.point = point;
                drag.time = now;
                drag.pointer_velocity = 0.0;
                drag.claimed = false;
                let playback = self.motion_playback.entry(node.id).or_default();
                playback.progress_is_interpolated = progress_is_interpolated;
                playback.drag = Some(drag);
                return false;
            }
        }
        if let Some((child, offset)) = child_boundary {
            self.offsets.insert(child.to_owned(), offset);
        }
        let seconds = now - drag.time;
        drag.pointer_velocity = if seconds > 0.0 {
            pointer_delta / seconds as f32
        } else {
            0.0
        };
        drag.point = point;
        drag.time = now;
        drag.claimed = true;
        if scroll.is_some() {
            if next != self.motion_graph_progress(node.id) {
                self.seek_motion_progress(node.id, next, true);
                let playback = self.motion_playback.entry(node.id).or_default();
                playback.progress_is_interpolated = progress_is_interpolated;
                playback.nested_scroll = Some((now, drag.pointer_velocity * progress_per_unit));
                frame.input.scroll[axis] = 0.0;
            }
            return false;
        }
        self.seek_motion_progress(node.id, next, true);
        let playback = self.motion_playback.entry(node.id).or_default();
        playback.progress_is_interpolated = progress_is_interpolated;
        playback.drag = Some(drag);
        true
    }

    pub(super) fn wake_for_motion_frame(&self, id: &str, frame: &mut Frame<'_>) {
        if let Some((last, _)) = self
            .motion_playback
            .get(id)
            .and_then(|playback| playback.nested_scroll)
        {
            frame.wake_at(last + NESTED_SCROLL_IDLE);
        }
        if self.motion_playback.get(id).is_some_and(|playback| {
            playback.schedule_ready
                && playback.target.is_none()
                && (playback.progress <= 0.0 || playback.progress >= 1.0)
        }) || self.motion_auto_candidate(id).is_some()
        {
            frame.wake_at(frame.time() + 1.0 / 60.0);
        }
    }

    /// Install units for each logical StateSet variant's four thresholds.
    pub fn install_motion_variant_units(&mut self, scene: &'static str, state: &'static str, units: &[[MotionDimensionUnit; 4]]) {
        self.motion_variant_units.insert((scene, state), units.to_vec());
    }

    pub(super) fn resolve_motion_variants(&mut self, id: &str, bounds: Rect) {
        let Some((id, (edges, active))) = self.motion_transitions.get_key_value(id).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else {
            return;
        };
        let edge = edges[active];
        if edge.responsive_pairs.is_empty() {
            return;
        }
        // AndroidX transitionToState(id) passes unspecified dimensions to
        // StateSet.convertToConstraintSet. For an unknown current state this
        // chooses the state's base set, not a viewport-selected variant.
        if self.motion_dynamic_starts.contains_key(id) {
            let end = self.motion_playback.get(id).and_then(|playback| playback.responsive_slot_override)
                .filter(|(is_end, _)| *is_end).map_or(0, |(_, slot)| slot);
            if self.motion_playback.get(id).is_some_and(|playback| playback.responsive_slots != (0, end)) {
                self.apply_motion_variant_pair(id, edge, 0, end);
            }
            return;
        }
        let density = self.dp(1.0);
        let font_scale = self.effective_font_scale();
        let (width, height) = (bounds.width / density, bounds.height / density);
        let start_units = self.motion_variant_units.get(&(id, edge.start_state));
        let end_units = self.motion_variant_units.get(&(id, edge.end_state));
        let playback = self.motion_playback.entry(id).or_default();
        let choose = |variants: &[MotionStateVariant], current: usize, units: Option<&Vec<[MotionDimensionUnit; 4]>>| {
            let matches = |index: usize, variant: &MotionStateVariant| variant.matches(width, height,
                units.and_then(|units| units.get(index)).copied().unwrap_or_default(), density, font_scale);
            if current != 0
                && variants
                    .get(current - 1)
                    .is_some_and(|variant| matches(current - 1, variant))
            {
                return current;
            }
            variants
                .iter()
                .enumerate().rfind(|(index, variant)| matches(*index, variant)).map(|(index, _)| index)
                .map_or(0, |index| index + 1)
        };
        let (mut start, mut end) = (
            choose(edge.start_variants, playback.responsive_slots.0, start_units),
            choose(edge.end_variants, playback.responsive_slots.1, end_units),
        );
        if let Some((is_end, slot)) = playback.responsive_slot_override {
            if is_end { end = slot; } else { start = slot; }
        }
        if (start, end) == playback.responsive_slots {
            return;
        }
        self.apply_motion_variant_pair(id, edge, start, end);
        if let Some(current) = self.motion_graph_current_state(id) {
            self.apply_current_motion_state_tags(id, current);
        }
    }

    fn apply_motion_variant_pair(
        &mut self,
        id: &'static str,
        edge: MotionTransition,
        start: usize,
        end: usize,
    ) {
        self.motion_descendant_roots.remove(id);
        self.motion_trigger_patterns_dirty.insert(id);
        self.motion_position_patterns_dirty.insert(id);
        let index = start * (1 + edge.end_variants.len()) + end;
        let (start_node, scene) = if index == 0 {
            (edge.start, edge.scene)
        } else {
            let Some(pair) = edge.responsive_pairs.get(index - 1) else {
                return;
            };
            (pair.start, pair.scene)
        };
        let active = self.motion_transitions.get(id).map(|(_, active)| *active);
        let old_slots = self.motion_playback.get(id).map_or((0, 0), |p| p.responsive_slots);
        let old_pair = old_slots.0 * (1 + edge.end_variants.len()) + old_slots.1;
        let group = active.map(|active| self.motion_trigger_edge_groups.get(&(id, active)).copied().unwrap_or(active));
        if let (Some(active), Some(group)) = (active, group) {
            for (&(owner, key), &tracker) in &self.motion_trigger_states {
                if owner == id && let Some(&identity) = self.motion_trigger_key_identity.get(&(id, active, old_pair, key)) {
                    self.motion_trigger_identity_history.insert((id, group, identity), tracker);
                }
            }
        }
        let playback = self.motion_playback.entry(id).or_default();
        playback.responsive_slots = (start, end);
        playback.responsive_start = Some(start_node);
        let previous = self.motion_scenes.insert(id, scene);
        self.motion_trigger_states.retain(|(owner, index), _| {
            *owner != id
                || active.is_none_or(|active| !self.motion_trigger_key_identity.contains_key(&(id, active, old_pair, *index))) && previous.is_some_and(|old| {
                    match (old.key_triggers.get(*index), scene.key_triggers.get(*index)) {
                        (Some(a), Some(b)) => a.same_definition(*b),
                        (None, None) => true,
                        _ => false,
                    }
                })
        });
        if let (Some(active), Some(group)) = (active, group) {
            for key in 0..scene.key_triggers.len() {
                if let Some(&identity) = self.motion_trigger_key_identity.get(&(id, active, index, key))
                    && let Some(&tracker) = self.motion_trigger_identity_history.get(&(id, group, identity)) {
                    let representative = self.motion_trigger_key_groups.get(&(id, active, index, key)).copied().unwrap_or(key);
                    self.motion_trigger_states.insert((id, representative), tracker);
                }
            }
        }
    }

    pub(super) fn motion_start_node(&self, id: &str) -> Option<&'static Node> {
        let (transitions, active) = self.motion_transitions.get(id)?;
        Some(
            self.motion_playback
                .get(id)
                .and_then(|playback| playback.responsive_start)
                .unwrap_or(transitions[*active].start),
        )
    }

    /// Seek to a scene position and stop timed playback. Values outside 0..=1
    /// extrapolate, as AndroidX `setProgress` permits despite its warning.
    pub fn set_motion_progress(&mut self, id: &str, progress: f32) {
        self.seek_motion_progress(id, progress, false);
    }

    pub(super) fn seek_motion_progress(&mut self, id: &str, progress: f32, preserve_samples: bool) {
        if progress.is_finite()
            && let Some((&id, _)) = self.motion_scenes.get_key_value(id)
        {
            self.motion_finished_independent.retain(|(scene, _), _| *scene != id);
            self.remember_motion_click_state(id);
            if !preserve_samples {
                self.motion_layout_derivatives.retain(|(scene, _), _| *scene != id);
            }
            self.motion_set_animations.remove(id);
            let playback = self.motion_playback.entry(id).or_default();
            playback.completed_temporary_duration = None;
            playback.instant_auto_hops = 0;
            if !preserve_samples {
                playback.last_sample = None;
                playback.sample_velocity = 0.0;
            }
            playback.progress_is_interpolated = false;
            playback.progress = progress;
            playback.reported_target = None;
            playback.transition_duration_override = None;
            playback.target = None;
            playback.release_profile = None;
            playback.touch_interpolator_active = false;
            playback.retained_touch_profile = None;
            playback.nested_scroll = None;
            playback.last_tick = None;
            self.remember_motion_click_state(id);
        }
    }

    /// Sample the active scene interpolator once, then seek to that position.
    pub fn set_motion_interpolated_progress(&mut self, id: &str, position: f32) -> bool {
        let Some((&id, scene)) = self.motion_scenes.get_key_value(id) else {
            return false;
        };
        if !position.is_finite() {
            return false;
        }
        let progress = scene.easing.sample_interpolator(position);
        if !progress.is_finite() {
            return false;
        }
        self.set_motion_progress(id, progress);
        self.motion_playback
            .entry(id)
            .or_default()
            .progress_is_interpolated = true;
        true
    }

    /// Seek and run the active transition toward the endpoint selected by velocity.
    /// A zero velocity selects the nearest endpoint, with a tie toward the start.
    pub fn set_motion_progress_with_velocity(
        &mut self,
        id: &str,
        progress: f32,
        velocity: f32,
    ) -> bool {
        if !progress.is_finite() || !velocity.is_finite() || !self.motion_scenes.contains_key(id) {
            return false;
        }
        self.set_motion_progress(id, progress);
        let toward_end = if velocity == 0.0 {
            progress > 0.5
        } else {
            velocity > 0.0
        };
        let endpoint = if toward_end { 1.0 } else { 0.0 };
        if progress != endpoint {
            self.play_motion(id, toward_end);
        }
        true
    }

    /// Play toward the selected endpoint from the last rendered position.
    pub fn play_motion(&mut self, id: &str, toward_end: bool) {
        self.animate_motion_progress(id, if toward_end { 1.0 } else { 0.0 });
    }

    /// Play toward a finite progress value using the active transition's timing.
    pub fn animate_motion_progress(&mut self, id: &str, progress: f32) -> bool {
        if !progress.is_finite() {
            return false;
        }
        let Some((&id, &scene)) = self.motion_scenes.get_key_value(id) else {
            return false;
        };
        self.motion_finished_independent.retain(|(scene, _), _| *scene != id);
        self.remember_motion_click_state(id);
        self.motion_set_animations.remove(id);
        if let Some(dynamic) = self.motion_dynamic_starts.get_mut(id) { dynamic.easing = scene.easing; }
        let playback = self.motion_playback.entry(id).or_default();
        playback.completed_temporary_duration = None;
        playback.last_progress_interpolator = Some(scene.easing);
        playback.instant_auto_hops = 0;
        playback.release_profile = None;
        playback.touch_interpolator_active = false;
        playback.retained_touch_profile = None;
        playback.nested_scroll = None;
        playback.transition_duration_override = None;
        playback.reported_target = None;
        playback.target = Some(progress);
        playback.last_tick = None;
        true
    }

    /// Register spring parameters independently of the OnSwipe auto-completion mode.
    pub fn set_motion_spring_config(&mut self, scene: &str, edge: usize, config: MotionSpringConfig) -> bool {
        let Some((&id, (edges, _))) = self.motion_transitions.get_key_value(scene) else { return false };
        if edge >= edges.len() || edges[edge].scene.swipe.is_none()
            || !config.mass.is_finite() || config.mass <= 0.0
            || !(config.stiffness.is_nan() || config.stiffness.is_finite() && config.stiffness > 0.0)
            || !config.damping.is_finite() || !(config.threshold.is_nan() || config.threshold.is_finite()) { return false; }
        self.motion_spring_configs.insert((id, edge), config);
        true
    }

    /// Spring toward a progress value using the active OnSwipe spring configuration.
    /// `now` uses the same seconds-based clock as the host's rendered frames.
    pub fn spring_motion_to(&mut self, scene: &str, target: f32, velocity: f32, now: f64) -> bool {
        if !target.is_finite() || !velocity.is_finite() || !now.is_finite() { return false; }
        let Some((&id, _)) = self.motion_scenes.get_key_value(scene) else { return false };
        if self.motion_set_animations.contains_key(id) { return false; }
        let Some(swipe) = self.effective_motion_scene(id).and_then(|scene| scene.swipe) else { return false };
        let active = self.motion_transitions.get(id).map(|(_, active)| *active);
        let config = active.and_then(|edge| self.motion_spring_configs.get(&(id, edge)).copied())
            .or(swipe.spring).unwrap_or(MotionSpringConfig { mass: 1.0, stiffness: f64::NAN, damping: 10.0,
                threshold: f64::NAN, bounce_start: false, bounce_end: false });
        let progress = self.motion_graph_progress(id);
        if progress == target { return true; }
        self.remember_motion_click_state(id);
        let playback = self.motion_playback.entry(id).or_default();
        playback.completed_temporary_duration = None;
        playback.instant_auto_hops = 0;
        playback.nested_scroll = None;
        playback.reported_target = None;
        playback.target = Some(target);
        playback.retained_spring_target = Some(target);
        // The pinned SpringStopEngine stores the supplied velocity separately;
        // its integrator keeps the velocity from the previous spring run.
        playback.release_profile = Some(MotionReleaseProfile::Spring(MotionSpring {
            config, position: progress, velocity: playback.spring_velocity, started: now, last_elapsed: 0.0,
        }));
        playback.touch_interpolator_active = true;
        playback.release_interpolator_velocity = None;
        playback.retained_touch_profile = playback.release_profile;
        playback.last_tick = None;
        true
    }

    /// Start an AndroidX touch-completion profile with an explicit destination.
    /// `now` uses the same seconds-based clock as the host's rendered frames.
    pub fn touch_animate_motion_to(&mut self, scene: &str, mode: MotionSwipeRelease,
        target: f32, velocity: f32, now: f64) -> bool {
        if !target.is_finite() || !velocity.is_finite() || !now.is_finite() { return false; }
        let Some((&id, _)) = self.motion_scenes.get_key_value(scene) else { return false };
        if self.motion_set_animations.contains_key(id) { return false; }
        let progress = self.motion_graph_progress(id);
        if progress == target { return true; }
        if mode == MotionSwipeRelease::Stop {
            let playback = self.motion_playback.entry(id).or_default();
            let (retained, effective_target, reported_target) = if playback.touch_interpolator_active {
                match playback.retained_touch_profile {
                    Some(MotionReleaseProfile::Complete(mut profile)) => {
                        let end = profile.sample(f64::INFINITY).0;
                        let same_target = (end - target).abs() <= 0.00001;
                        // Android retains the existing StopLogic destination
                        // even when the requested goal is in another direction.
                        profile.started = now;
                        (Some(MotionReleaseProfile::Complete(profile)), end,
                            (!same_target).then_some(target))
                    }
                    Some(MotionReleaseProfile::Decelerate(mut profile)) => {
                        let stop = profile.stop_position();
                        profile.started = now;
                        (Some(MotionReleaseProfile::Decelerate(profile)), stop, Some(target))
                    }
                    Some(MotionReleaseProfile::Spring(mut profile)) => {
                        let Some(destination) = playback.retained_spring_target else { return false };
                        // AndroidX restarts the outer animation clock without
                        // resetting the spring engine's own last sample time.
                        profile.started = now;
                        (Some(MotionReleaseProfile::Spring(profile)), destination,
                            (destination != target).then_some(target))
                    }
                    _ => return false,
                }
            } else { (None, target, None) };
            playback.completed_temporary_duration = None;
            playback.release_interpolator_velocity = None;
            playback.retained_display_progress = None;
            playback.reported_target = reported_target;
            playback.target = Some(effective_target);
            playback.release_profile = retained;
            playback.last_tick = Some(now);
            playback.nested_scroll = None;
            return true;
        }
        let Some(swipe) = self.effective_motion_scene(id).and_then(|scene| scene.swipe) else { return false };
        let end = match mode {
            MotionSwipeRelease::Start | MotionSwipeRelease::NeverToEnd => 0.0,
            MotionSwipeRelease::End | MotionSwipeRelease::NeverToStart => 1.0,
            _ => target,
        };
        let deceleration = MotionDeceleration { origin: progress, velocity, acceleration: swipe.max_acceleration, started: now };
        let stop = deceleration.stop_position();
        let decelerate = mode == MotionSwipeRelease::Decelerate
            || mode == MotionSwipeRelease::DecelerateAndComplete && !(0.0..=1.0).contains(&stop);
        let duration = self.motion_transition_duration(id).unwrap_or_default() as f32;
        self.remember_motion_click_state(id);
        let playback = self.motion_playback.entry(id).or_default();
        playback.completed_temporary_duration = None;
        playback.instant_auto_hops = 0;
        playback.nested_scroll = None;
        playback.reported_target = decelerate.then_some(target);
        playback.target = Some(if decelerate { stop } else { end });
        playback.retained_spring_target = Some(end);
        playback.release_profile = Some(if decelerate {
            MotionReleaseProfile::Decelerate(deceleration)
        } else if mode != MotionSwipeRelease::DecelerateAndComplete && swipe.spring.is_some() {
            MotionReleaseProfile::Spring(MotionSpring { config: swipe.spring.unwrap(), position: progress,
                velocity: playback.spring_velocity, started: now, last_elapsed: 0.0 })
        } else {
            MotionReleaseProfile::Complete(MotionCompletion::new(deceleration, end, duration, swipe.max_velocity, playback.stoplogic_stage3_end))
        });
        if let Some(MotionReleaseProfile::Complete(profile)) = playback.release_profile {
            playback.stoplogic_stage3_end = profile.stage3_end;
        }
        playback.touch_interpolator_active = true;
        playback.release_interpolator_velocity = None;
        playback.retained_touch_profile = playback.release_profile;
        playback.last_tick = None;
        true
    }

    /// Set AndroidX's onInterceptTouchReturnSwipe flag on an installed edge.
    pub fn set_motion_intercept_touch_return_swipe(&mut self, scene: &str, edge: usize, enabled: bool) -> bool {
        let Some((id, (edges, _))) = self.motion_transitions.get_key_value(scene).map(|(&key, (edges, active))| (key, (edges.clone(), *active))) else { return false };
        if edge >= edges.len() { return false; }
        if enabled { self.motion_intercept_touch_flags.insert((id, edge)); }
        else { self.motion_intercept_touch_flags.remove(&(id, edge)); }
        true
    }

    /// Control whether touch, wheel and XML click triggers can drive the scene.
    pub fn set_motion_interaction_enabled(&mut self, scene: &str, enabled: bool) -> bool {
        let Some((&id, _)) = self.motion_scenes.get_key_value(scene) else {
            return false;
        };
        let playback = self.motion_playback.entry(id).or_default();
        playback.interaction_disabled = !enabled;
        if !enabled {
            playback.auto_touch = false;
            playback.drag = None;
            playback.nested_scroll = None;
        }
        true
    }

    /// Return the current interaction setting for an installed scene.
    pub fn motion_interaction_enabled(&self, scene: &str) -> Option<bool> {
        self.motion_scenes.get(scene)?;
        Some(
            !self
                .motion_playback
                .get(scene)
                .is_some_and(|p| p.interaction_disabled),
        )
    }

    /// Control whether the scene automatically leaves matching endpoints.
    pub fn set_motion_auto_transition_enabled(&mut self, id: &str, enabled: bool) {
        if let Some((&id, _)) = self.motion_scenes.get_key_value(id) {
            self.motion_playback.entry(id).or_default().auto_disabled = !enabled;
        }
    }

    fn reset_motion_listener(&mut self, id: &'static str, progress: f32) {
        let playback = self.motion_playback.entry(id).or_default();
        playback.listener_progress = progress;
        playback.listener_started = false;
    }

    fn record_motion_set_animation_progress(&mut self, id: &'static str, progress: f32, completed: bool, now: f64) {
        let Some(animation) = self.motion_set_animations.get_mut(id) else { return };
        let changed = progress != animation.listener_progress;
        let started = changed && !animation.listener_started;
        animation.sample_velocity = animation.listener_time.replace(now)
            .filter(|&prior| now > prior)
            .map_or(0.0, |prior| ((progress - animation.listener_progress) as f64 / (now - prior)) as f32);
        animation.listener_progress = progress;
        animation.listener_started |= changed;
        let destination = animation.destination;
        if completed && self.motion_schedules.get(id).is_some_and(|queue| !queue.is_empty()) {
            self.motion_playback.entry(id).or_default().schedule_ready = true;
        }
        let kinds = [started.then_some(MotionTransitionEventKind::Started),
            changed.then_some(MotionTransitionEventKind::Changed { progress }),
            (completed && animation.listener_started).then_some(MotionTransitionEventKind::Completed { state: destination })];
        for kind in kinds.into_iter().flatten() {
            if self.motion_transition_events.len() == 256 { self.motion_transition_events.pop_front(); }
            self.motion_transition_events.push_back(MotionTransitionEvent {
                scene: id, transition: "", start_state: "@androidx/view_transition", end_state: destination, kind,
            });
        }
    }

    fn record_motion_progress(&mut self, id: &'static str) {
        let Some((transitions, active)) = self.motion_transitions.get(id).cloned() else {
            return;
        };
        let edge = transitions[active];
        let dynamic = self.motion_dynamic_starts.contains_key(id);
        let playback = self.motion_playback.entry(id).or_default();
        let progress = playback.progress;
        let changed = progress != playback.listener_progress;
        playback.listener_progress = progress;
        let started =
            (changed && !playback.listener_started).then_some(MotionTransitionEventKind::Started);
        let completed = if playback.target.is_none() && (changed || playback.listener_started) {
            match progress {
                value if value <= 0.0 && !dynamic => Some(MotionTransitionEventKind::Completed {
                    state: edge.start_state,
                }),
                value if value >= 1.0 => Some(MotionTransitionEventKind::Completed {
                    state: edge.end_state,
                }),
                _ => None,
            }
        } else {
            None
        };
        playback.listener_started = completed.is_none() && (changed || playback.listener_started);
        if completed.is_some()
            && self
                .motion_schedules
                .get(id)
                .is_some_and(|queue| !queue.is_empty())
        {
            playback.schedule_ready = true;
        }
        let changed = changed.then_some(MotionTransitionEventKind::Changed { progress });
        for kind in [started, changed, completed].into_iter().flatten() {
            if self.motion_transition_events.len() == 256 {
                self.motion_transition_events.pop_front();
            }
            self.motion_transition_events
                .push_back(MotionTransitionEvent {
                    scene: id,
                    transition: if dynamic { "" } else { edge.id },
                    start_state: if dynamic { "" } else { edge.start_state },
                    end_state: edge.end_state,
                    kind,
                });
        }
    }

    /// Drain transition lifecycle events in delivery order.
    pub fn take_motion_transition_events(
        &mut self,
    ) -> std::collections::VecDeque<MotionTransitionEvent> {
        std::mem::take(&mut self.motion_transition_events)
    }

    /// Drain threshold events. Callback names are data for the application's dispatcher.
    pub fn take_motion_trigger_events(&mut self) -> std::collections::VecDeque<MotionTriggerEvent> {
        std::mem::take(&mut self.motion_trigger_events)
    }

    /// Return the signed change in normalized progress per second on the last rendered frame.
    pub fn motion_velocity(&self, id: &str) -> Option<f32> {
        self.motion_scenes.get(id)?;
        if let Some(animation) = self.motion_set_animations.get(id) { return Some(animation.sample_velocity); }
        Some(
            self.motion_playback
                .get(id)
                .map_or(0.0, |playback| playback.sample_velocity),
        )
    }

    /// Return the last velocity reported by an AndroidX-style release
    /// interpolator, or None before one has been sampled or after a seek.
    /// SpringStopEngine reports zero here even while its integrator moves.
    pub fn motion_release_interpolator_velocity(&self, id: &str) -> Option<f32> {
        let playback = self.motion_playback.get(id)?;
        playback.touch_interpolator_active.then_some(playback.release_interpolator_velocity).flatten()
    }

    /// Return the layout-space velocity at a fractional point in a direct child.
    /// Static mode reports logical pixels per unit progress, otherwise per second.
    /// Geometry is sampled at the last render.
    pub fn motion_view_layout_velocity(
        &self,
        id: &str,
        child: &str,
        point: [f32; 2],
        static_velocity: bool,
    ) -> Option<[f32; 2]> {
        let (&id, _) = self.motion_scenes.get_key_value(id)?;
        let derivative = self.motion_layout_derivatives.get(&(id, child))?;
        let [dx, dy, dw, dh] = if static_velocity {
            derivative.layout
        } else {
            derivative.layout_speed
        };
        Some([dx + point[0] * dw, dy + point[1] * dh])
    }

    /// Return a child's point velocity including its sampled view transform.
    /// Use fractional coordinates and the same units as motion_view_layout_velocity.
    pub fn motion_view_post_layout_velocity(
        &self,
        id: &str,
        child: &str,
        point: [f32; 2],
        static_velocity: bool,
    ) -> Option<[f32; 2]> {
        let (&id, _) = self.motion_scenes.get_key_value(id)?;
        let derivative = self.motion_layout_derivatives.get(&(id, child))?;
        let [origin, right, bottom] = if static_velocity {
            derivative.transformed
        } else {
            derivative.transformed_speed
        };
        Some(std::array::from_fn(|axis| {
            origin[axis]
                + point[0] * (right[axis] - origin[axis])
                + point[1] * (bottom[axis] - origin[axis])
        }))
    }

    /// Return the active playback destination, or the held position when idle.
    pub fn motion_target_progress(&self, id: &str) -> Option<f32> {
        self.motion_scenes.get(id)?;
        if self.motion_set_animations.contains_key(id) || self.motion_playback.get(id).is_some_and(|p| p.completed_temporary_duration.is_some()) { return Some(1.0); }
        Some(
            self.motion_playback
                .get(id)
                .map_or(0.0, |playback| playback.reported_target.unwrap_or_else(|| playback.target.unwrap_or(playback.progress))),
        )
    }

    /// Return the last sampled progress of the active timeline.
    pub fn motion_progress(&self, id: &str) -> f32 {
        self.motion_set_animations.get(id).map_or_else(|| {
            if self.motion_playback.get(id).is_some_and(|p| p.completed_temporary_duration.is_some()) { 1.0 } else { self.motion_graph_progress(id) }
        }, |animation| animation.listener_progress)
    }

    fn motion_graph_progress(&self, id: &str) -> f32 {
        self.motion_playback
            .get(id)
            .map_or(0.0, |playback| playback.progress)
    }

    // Predict the frame's playhead without advancing its clock or callbacks.
    // Parent measurement runs before the nested scene's normal sample.
    fn predicted_motion_progress(&self, id: &str, playback: MotionPlayback, now: f64, reduced: bool) -> f32 {
        let resumed = playback.target.is_none() && playback.retained_display_progress.is_some()
            && playback.reported_target.is_some_and(|goal| goal != playback.progress)
            && playback.scene_time_cycles_running && !reduced;
        let mut profile = playback.release_profile;
        let target = if resumed {
            profile = playback.retained_touch_profile;
            match profile {
                Some(MotionReleaseProfile::Decelerate(p)) => Some(p.stop_position()),
                Some(MotionReleaseProfile::Complete(p)) => Some(p.sample(f64::INFINITY).0),
                Some(MotionReleaseProfile::Spring(_)) => playback.retained_spring_target,
                None => None,
            }
        } else { playback.target };
        let Some(target) = target else {
            return playback.retained_display_progress.filter(|_| playback.reported_target.is_some())
                .unwrap_or(playback.progress);
        };
        if reduced { return target; }
        if let Some(mut profile) = profile {
            let (position, stopped) = match &mut profile {
                MotionReleaseProfile::Decelerate(deceleration) => {
                    let (position, bounded) = deceleration.bounded_sample(now);
                    let stopped = now - deceleration.started >= f64::from(deceleration.velocity.abs() / deceleration.acceleration);
                    (position, stopped || bounded)
                }
                MotionReleaseProfile::Complete(completion) => completion.sample(now),
                MotionReleaseProfile::Spring(spring) => spring.advance(now, target),
            };
            let position = match profile {
                MotionReleaseProfile::Spring(_) => if stopped { target } else { position },
                MotionReleaseProfile::Complete(completion) => completion.androidx_bounded_position(now, position),
                MotionReleaseProfile::Decelerate(_) => position,
            };
            let reference_stopped = match profile {
                MotionReleaseProfile::Complete(completion) => completion.androidx_is_stopped(now),
                _ => stopped,
            };
            if let Some(goal) = playback.reported_target
                && (reference_stopped || matches!(profile, MotionReleaseProfile::Decelerate(_)))
                && if goal > playback.progress { position >= goal } else { position <= goal }
            {
                return goal;
            }
            return position;
        }
        let duration = playback.transition_duration_override.or_else(|| self.motion_transition_duration(id)).unwrap_or(0.0);
        if duration <= 0.0 { return target; }
        let elapsed = playback.last_tick.map_or(0.0, |prior| (now - prior).max(0.0));
        let distance = target - playback.progress;
        let step = (elapsed / duration) as f32;
        if distance.abs() <= step { target } else { playback.progress + step.copysign(distance) }
    }

    fn remember_motion_click_state(&mut self, id: &str) {
        // AndroidX starts an automatic transition before attaching listeners
        // for its source state; existing listeners remain attached instead.
        if self.motion_playback.get(id).is_some_and(|playback| playback.target.is_some())
            || self.motion_auto_candidate(id).is_some() {
            return;
        }
        if let Some(current) = self.motion_graph_current_state(id)
            && let Some(playback) = self.motion_playback.get_mut(id)
        {
            playback.click_listener_state = Some(current);
        }
    }
}

pub(super) fn handle_click(
    scene_id: &str,
    action: Option<&str>,
    state: &mut LayoutState,
    frame: &mut Frame<'_>,
) {
    if state.motion_interaction_enabled(scene_id) != Some(true) {
        return;
    }
    let Some(target) = action else { return };
    if state.motion_transitions.contains_key(scene_id)
        && state.motion_playback.get(scene_id).is_none_or(|playback| playback.click_listener_state.is_none()) {
        return;
    }
    // Abstract listeners are installed after concrete listeners, even when
    // their destination is the current state and no generated edge is needed.
    if let Some(&destination) = state.motion_abstract_clicks.get(&(scene_id, target))
        && state.motion_graph_current_state(scene_id) == Some(destination)
    {
        return;
    }
    if let Some(&destination) = state.motion_abstract_clicks.get(&(scene_id, target))
        && state.motion_graph_current_state(scene_id).is_some_and(|current|
            state.motion_inserted_set_bases.contains_key(&(scene_id, current)))
    {
        if let Some(&template) = state.motion_abstract_click_templates.get(&(scene_id, target))
            && let Some((&id, _)) = state.motion_transitions.get_key_value(scene_id)
            && let Some(current) = state.motion_graph_current_state(id)
            && let Some(edge) = state.ensure_inserted_motion_edge_with_template(id, current, destination, None, Some(template))
        {
            state.activate_motion_transition(id, edge, 0.0);
            state.play_motion(id, true);
            frame.wake_at(frame.time() + 1.0 / 60.0);
            return;
        }
        if state.transition_motion_to_state(scene_id, destination) {
            frame.wake_at(frame.time() + 1.0 / 60.0);
        }
        return;
    }
    if state.motion_graph_current_state(scene_id).is_none()
        && let Some(&destination) = state.motion_abstract_clicks.get(&(scene_id, target))
    {
        if state.transition_motion_to_state(scene_id, destination) {
            frame.wake_at(frame.time() + 1.0 / 60.0);
        }
        return;
    }
    let current = state.motion_graph_current_state(scene_id);
    if current.is_some() { state.remember_motion_click_state(scene_id); }
    let listener_state = state.motion_playback.get(scene_id).and_then(|p| p.click_listener_state).or(current);
    let candidate = listener_state.and_then(|current| {
        let (id, (edges, active)) = state.motion_transitions.get_key_value(scene_id).map(|(&key, (edges, active))| (key, (edges.clone(), *active)))?;
        edges.iter().enumerate().rev().find_map(|(index, edge)| {
            if index == active && state.motion_dynamic_starts.contains_key(id) { return None; }
            let toward_end = if edge.start_state == current {
                true
            } else if edge.end_state == current {
                false
            } else {
                return None;
            };
            let trigger = edge.scene.on_click.iter().rev().find(|click| {
                click.target == target && click.action.supports_direction(toward_end)
            })?;
            Some((id, index, active, toward_end, trigger.action))
        })
    });
    let click = if let Some((id, index, active, toward_end, click)) = candidate {
        if current.is_none() && index != active { return; }
        if index != active {
            state.activate_motion_transition(id, index, if toward_end { 0.0 } else { 1.0 });
        }
        click
    } else {
        if state.motion_dynamic_starts.contains_key(scene_id) { return; }
        if listener_state.is_some() { return; }
        if state.motion_graph_current_state(scene_id).is_some() {
            return;
        }
        let Some(trigger) = state
            .motion_scenes
            .get(scene_id)
            .and_then(|scene| scene.on_click.iter().find(|click| click.target == target))
        else {
            return;
        };
        trigger.action
    };
    let toward_end = state.motion_graph_progress(scene_id) <= 0.5;
    let (end, jump) = match click {
        MotionClickAction::JumpToStart => (false, true),
        MotionClickAction::JumpToEnd => (true, true),
        MotionClickAction::AnimateToStart => (false, false),
        MotionClickAction::AnimateToEnd => (true, false),
        MotionClickAction::Toggle => (toward_end, false),
        MotionClickAction::JumpToggle => (toward_end, true),
        MotionClickAction::AnimateEndJumpStart => (toward_end, !toward_end),
        MotionClickAction::JumpEndAnimateStart => (toward_end, toward_end),
    };
    if jump {
        state.set_motion_progress(scene_id, if end { 1.0 } else { 0.0 });
    } else {
        state.play_motion(scene_id, end);
    }
    frame.wake_at(frame.time() + 1.0 / 60.0);
}

#[derive(Clone, Copy)]
pub(super) struct MotionChildVisual {
    pub node_id: &'static str,
    pub visibility: Visibility,
    pub alpha: f32,
    pub elevation: Option<f32>,
    pub depth: f32,
    base_elevation: f32,
    translation_z: f32,
    pub background_color: Option<crate::Color>,
    pub text_color: Option<crate::Color>,
    pub progress: Option<i32>,
    pub animated_progress: Option<f32>,
    pub clip_child: bool,
    // Pivot offsets are already resolved in logical pixels.
    pub transform: Option<(ViewTransformSpec, [f32; 2])>,
}

/// A root view is painted before its child controllers are sampled, so advance
/// its independent overlay before painting. The normal sampler sees the same
/// timestamp and handles completion and callbacks afterward.
pub(super) fn prepare_root_independent_view(scene: &'static str, frame: &mut Frame<'_>, state: &mut LayoutState) {
    if state.motion_playback.get(scene).is_some_and(|playback|
        playback.target.is_some() || playback.drag.is_some() || playback.nested_scroll.is_some() || playback.scene_time_cycles_running)
        || state.motion_set_animations.contains_key(scene) {
        state.motion_finished_independent.retain(|(owner, _), _| *owner != scene);
    }
    let density = state.effective_density();
    let font_scale = state.effective_font_scale();
    let touch_enabled = state.motion_current_state(scene).is_some()
        && !state.motion_set_animations.get(scene).is_some_and(|animation| animation.listener_progress > 0.0);
    let exited = touch_enabled && !frame.input.pressed && frame.input.pointer.is_some_and(|point| {
        let Some(animation) = state.motion_independent_views.get(&(scene, scene)) else { return false };
        if animation.last_pointer == Some(point) { return false; }
        let Some((_, _, hit)) = state.motion_collision_bounds.get(&(scene, scene)) else { return false };
        let host = state.motion_root_viewports.get(scene).copied().unwrap_or_default();
        let local = [(point[0] - host.x).trunc(), (point[1] - host.y).trunc()];
        !hit.contains(local)
    });
    let Some(animation) = state.motion_independent_views.get_mut(&(scene, scene)) else { return };
    let now = frame.time();
    if frame.reduced_motion() {
        animation.progress = if animation.reversing { 0.0 } else { 1.0 };
    } else {
        if !animation.reversing && ((touch_enabled && frame.input.released) || exited || frame.input.cancelled || frame.input.blurred) {
            animation.reversing = true;
            animation.last_frame = Some(now);
        }
        let elapsed = (now - animation.last_frame.replace(now).unwrap_or(now)).max(0.0);
        let duration = if animation.reversing { animation.transition.up_duration.unwrap_or(animation.transition.duration) }
            else { animation.transition.duration };
        let step = if duration == 0.0 { 1.0 } else { (elapsed / duration) as f32 };
        animation.progress = if animation.reversing { (animation.progress - step).max(0.0) }
            else { (animation.progress + step).min(1.0) };
    }
    let progress = motion_view_adjusted_progress(animation.transition, scene,
        animation.transition.easing.sample_interpolator(animation.progress));
    for &track in animation.transition.time_cycles {
        if track.target.is_empty() || track.target == scene {
            let value = animation.time_phases.entry(track.property).or_default().sample(track, progress, frame, density, font_scale);
            animation.time_values.insert(track.property, value);
        }
    }
    let transition = animation.transition;
    let timed = animation.time_values.clone();
    state.sample_view_custom_tracks(scene, transition, progress, None);
    for (property, value) in timed {
        if let MotionProperty::Custom(name) = property { state.motion_custom_values.insert((scene, scene, name), value); }
    }
    for track in transition.cycles.iter().filter(|track| track.target.is_empty() || track.target == scene) {
        if let MotionProperty::Custom(name) = track.property {
            state.motion_custom_values.insert((scene, scene, name), MotionCustomValue::Float(track.sample(progress, density, font_scale)));
        }
    }
    let camera = ["cameraDistance", "CameraDistance", "setCameraDistance"].into_iter()
        .filter(|name| transition.custom_tracks.iter().any(|track| track.name == *name && !track.keys.is_empty()
            && (track.target.is_empty() || track.target == scene))
            || transition.cycles.iter().chain(transition.time_cycles).any(|track|
                matches!(track.property, MotionProperty::Custom(candidate) if candidate == *name)
                    && (track.target.is_empty() || track.target == scene)))
        .find_map(|name| state.motion_custom_values.get(&(scene, scene, name)).copied())
        .and_then(|value| nested_custom_value(value, MotionProperty::Progress, state));
    if let Some(value) = camera { state.set_view_camera_distance(scene, value); }
}

/// Sample a nested view's independent path in its immediate parent's coordinates.
pub(super) fn nested_independent_position(node: &Node, bounds: Rect, state: &mut LayoutState) -> Rect {
    let Some(scene) = state.motion_collect_scene else { return bounds };
    let Some(root) = state.motion_descendant_roots.get(scene).copied() else { return bounds };
    let parent = if node.id == scene {
        let host = state.motion_root_viewports.get(scene).copied().unwrap_or_default();
        Rect { x: host.x, y: host.y, ..root }
    }
        else if let Some(parent) = state.motion_parent_bounds.last().copied() { parent } else { return bounds };
    let scroll = if node.id == scene { [0.0; 2] } else { state.motion_parent_scroll.last().copied().unwrap_or([0.0; 2]) };
    let authored = node.view_transform().map_or([0.0; 2], |tr| [tr.tx_dp, tr.ty_dp]);
    let runtime = state.view_translation.get(node.id).copied().unwrap_or([0.0; 2]);
    let translated = [state.dp(authored[0] + runtime[0]), state.dp(authored[1] + runtime[1])];
    let animation = if state.motion_independent_views.contains_key(&(scene, node.id)) {
        state.motion_independent_views.get_mut(&(scene, node.id))
    } else { state.motion_finished_independent.get_mut(&(scene, node.id)) };
    let Some(animation) = animation else { return bounds };
    let Some(track) = animation.transition.position_tracks.iter()
        .find(|track| track.target.is_empty() || track.target == node.id) else { return bounds };
    let initial = Rect { x: bounds.x - parent.x + scroll[0] + translated[0], y: bounds.y - parent.y + scroll[1] + translated[1], ..bounds };
    let (base, viewport) = *animation.position_baseline.get_or_insert((initial, Rect { x: 0.0, y: 0.0, ..root }));
    let progress = animation.transition.easing.sample_interpolator(animation.progress);
    let sample = track.sample(base, base, viewport, MotionPathArc::Unspecified, false, track.eased_progress(progress));
    Rect { x: parent.x - scroll[0] + sample.x, y: parent.y - scroll[1] + sample.y, ..sample }
}

/// Hit-test the sampled nested overlay before its child is painted. This
/// does not capture an animation baseline or advance the timeline.
pub(super) fn nested_independent_hit_contains(node: &Node, bounds: Rect, state: &LayoutState, point: [f32; 2], position_sampled: bool) -> bool {
    let mut rect = bounds;
    if !position_sampled && let Some(scene) = state.motion_collect_scene
        && let Some(animation) = motion_independent_overlay(state, scene, node.id)
        && let Some(track) = animation.transition.position_tracks.iter().find(|track| track.target.is_empty() || track.target == node.id)
        && let Some(root) = state.motion_descendant_roots.get(scene).copied()
        && let Some(parent) = state.motion_parent_bounds.last().copied()
    {
        let scroll = state.motion_parent_scroll.last().copied().unwrap_or([0.0; 2]);
        let authored = node.view_transform().map_or([0.0; 2], |tr| [tr.tx_dp, tr.ty_dp]);
        let runtime = state.view_translation.get(node.id).copied().unwrap_or([0.0; 2]);
        let initial = Rect { x: bounds.x - parent.x + scroll[0] + state.dp(authored[0] + runtime[0]),
            y: bounds.y - parent.y + scroll[1] + state.dp(authored[1] + runtime[1]), ..bounds };
        let (base, viewport) = animation.position_baseline.unwrap_or((initial, Rect { x: 0.0, y: 0.0, ..root }));
        let progress = animation.transition.easing.sample_interpolator(animation.progress);
        let sample = track.sample(base, base, viewport, MotionPathArc::Unspecified, false, track.eased_progress(progress));
        rect = Rect { x: parent.x - scroll[0] + sample.x, y: parent.y - scroll[1] + sample.y, ..sample };
    }
    let transform = nested_independent_visual(node, rect, state).map(|(tr, pivot, _)| (tr, pivot))
        .or_else(|| node.view_transform().map(|tr| {
            let pivot = [tr.px.resolve(rect.width, state), tr.py.resolve(rect.height, state)];
            (tr, pivot)
        }));
    let visual = MotionChildVisual { node_id: node.id, visibility: Visibility::Visible, alpha: 1.0,
        elevation: None, depth: 0.0, base_elevation: 0.0, translation_z: 0.0,
        background_color: None, text_color: None, progress: None, animated_progress: None,
        clip_child: false, transform };
    contains_transformed_point(rect, visual, state, point)
}

fn nested_color_name(name: &str) -> bool {
    matches!(name, "backgroundColor" | "BackgroundColor" | "setBackgroundColor" | "textColor" | "TextColor" | "setTextColor")
}

pub(super) fn nested_independent_color(state: &LayoutState, node: &Node, background: bool) -> Option<crate::Color> {
    let scene = state.motion_collect_scene?;
    motion_independent_overlay(state, scene, node.id)?;
    let names = if background { ["backgroundColor", "BackgroundColor", "setBackgroundColor"] } else { ["textColor", "TextColor", "setTextColor"] };
    names.into_iter().find_map(|name| match state.motion_custom_values.get(&(scene, node.id, name)) {
        Some(MotionCustomValue::Color([r, g, b, a])) => Some(crate::Color(*r, *g, *b, *a)),
        _ => None,
    })
}

pub(super) fn nested_independent_progress(node: &Node, state: &LayoutState) -> Option<(&'static str, f32)> {
    let scene = state.motion_collect_scene?;
    let animation = motion_independent_overlay(state, scene, node.id)?;
    let transition = animation.transition;
    let progress = motion_view_adjusted_progress(transition, node.id, transition.easing.sample_interpolator(animation.progress));
    let matching = |target: &str| target.is_empty() || target == node.id;
    let mut value = transition.keys.iter().find(|track| track.property == MotionProperty::Progress && matching(track.target))
        .map(|track| track.sample(0.0, 0.0, progress));
    for track in transition.custom_tracks.iter().filter(|track| matching(track.target) && nested_custom_property(track.name) == Some(MotionProperty::Progress)) {
        if let Some(&custom) = state.motion_custom_values.get(&(scene, node.id, track.name))
            && let Some(number) = nested_custom_value(custom, MotionProperty::Progress, state)
        { value = Some(number); }
    }
    if let Some(timed) = animation.time_values.get(&MotionProperty::Progress) { value = Some(timed.channels()[0]); }
    for (&property, &timed) in &animation.time_values {
        if matches!(property, MotionProperty::Custom(name) if nested_custom_property(name) == Some(MotionProperty::Progress))
            && let Some(number) = nested_custom_value(timed, MotionProperty::Progress, state) { value = Some(number); }
    }
    for cycle in transition.cycles.iter().filter(|track| matching(track.target)) {
        if cycle.property == MotionProperty::Progress || matches!(cycle.property, MotionProperty::Custom(name) if nested_custom_property(name) == Some(MotionProperty::Progress)) {
            value = Some(cycle.sample(progress, state.effective_density(), state.effective_font_scale()));
        }
    }
    value.map(|value| (scene, value))
}

pub(super) fn nested_independent_integer_progress(node: &Node, state: &LayoutState) -> Option<i32> {
    let scene = state.motion_collect_scene?;
    motion_independent_overlay(state, scene, node.id)?;
    ["progress", "Progress", "setProgress"].into_iter().find_map(|name| match state.motion_custom_values.get(&(scene, node.id, name)) {
        Some(MotionCustomValue::Integer(value)) => Some(*value),
        _ => None,
    })
}

fn nested_custom_property(name: &str) -> Option<MotionProperty> {
    Some(match name {
        "alpha" | "Alpha" | "setAlpha" => MotionProperty::Alpha,
        "rotation" | "Rotation" | "setRotation" => MotionProperty::Rotation,
        "rotationX" | "RotationX" | "setRotationX" => MotionProperty::RotationX,
        "rotationY" | "RotationY" | "setRotationY" => MotionProperty::RotationY,
        "scaleX" | "ScaleX" | "setScaleX" => MotionProperty::ScaleX,
        "scaleY" | "ScaleY" | "setScaleY" => MotionProperty::ScaleY,
        "translationX" | "TranslationX" | "setTranslationX" => MotionProperty::TranslationX,
        "translationY" | "TranslationY" | "setTranslationY" => MotionProperty::TranslationY,
        "translationZ" | "TranslationZ" | "setTranslationZ" => MotionProperty::TranslationZ,
        "elevation" | "Elevation" | "setElevation" => MotionProperty::Elevation,
        "pivotX" | "PivotX" | "setPivotX" => MotionProperty::PivotX,
        "pivotY" | "PivotY" | "setPivotY" => MotionProperty::PivotY,
        "progress" | "Progress" | "setProgress" => MotionProperty::Progress,
        _ => return None,
    })
}

fn motion_view_controls_property(entry: MotionViewTransition, target: &str, property: MotionProperty) -> bool {
    let matches = |candidate| candidate == property || matches!(candidate,
        MotionProperty::Custom(name) if nested_custom_property(name) == Some(property));
    entry.keys.iter().any(|track| (track.target.is_empty() || track.target == target) && matches(track.property))
        || entry.cycles.iter().chain(entry.time_cycles).any(|track| (track.target.is_empty() || track.target == target) && matches(track.property))
        || entry.custom_tracks.iter().any(|track| (track.target.is_empty() || track.target == target)
            && !track.keys.is_empty() && nested_custom_property(track.name) == Some(property))
}

fn motion_view_controls_custom_name(entry: MotionViewTransition, target: &str, name: &str) -> bool {
    nested_custom_property(name).map_or_else(||
        entry.custom_tracks.iter().any(|track| (track.target.is_empty() || track.target == target) && track.name == name && !track.keys.is_empty())
            || entry.cycles.iter().chain(entry.time_cycles).any(|track| (track.target.is_empty() || track.target == target)
                && matches!(track.property, MotionProperty::Custom(candidate) if candidate == name)),
        |property| motion_view_controls_property(entry, target, property))
}

fn nested_custom_value(value: MotionCustomValue, property: MotionProperty, state: &LayoutState) -> Option<f32> {
    let spatial = matches!(property, MotionProperty::TranslationX | MotionProperty::TranslationY | MotionProperty::TranslationZ | MotionProperty::Elevation | MotionProperty::PivotX | MotionProperty::PivotY);
    Some(match value {
        MotionCustomValue::Float(v) => if spatial { v / state.effective_density() } else { v },
        MotionCustomValue::DimensionDp(v) => if spatial { v } else { state.dp(v) },
        MotionCustomValue::DimensionPx(v) => if spatial { v / state.effective_density() } else { v },
        MotionCustomValue::DimensionSp(v) => if spatial { v * state.effective_font_scale() } else { state.sp(v) },
        MotionCustomValue::PixelDimensionDp(v) => if spatial { state.dp(v) } else { state.dp(state.dp(v)) },
        MotionCustomValue::PixelDimensionSp(v) => if spatial { state.sp(v) } else { state.dp(state.sp(v)) },
        _ => return None,
    })
}

/// Sample elevation and Z translation for an independent nested view.
pub(super) fn nested_independent_elevation(node: &Node, state: &LayoutState) -> Option<f32> {
    nested_independent_depth(node, state).map(|[elevation, translation_z]| elevation + translation_z)
}

fn nested_independent_depth(node: &Node, state: &LayoutState) -> Option<[f32; 2]> {
    let scene = state.motion_collect_scene?;
    let animation = motion_independent_overlay(state, scene, node.id)?;
    let transition = animation.transition;
    let progress = motion_view_adjusted_progress(transition, node.id, transition.easing.sample_interpolator(animation.progress));
    let [mut elevation, mut translation_z] = animation.captured_nested_depth
        .map(|(values, density)| values.map(|value| value * density / state.effective_density()))
        .unwrap_or([node.motion_base_elevation(state), node.xml_translation_z().unwrap_or_default()]);
    let mut active = animation.captured_nested_depth.is_some();
    let matching = |target: &str| target.is_empty() || target == node.id;
    for track in transition.keys.iter().filter(|track| matching(track.target)) {
        let baseline = match track.property {
            MotionProperty::Elevation => elevation,
            MotionProperty::TranslationZ => translation_z,
            _ => continue,
        };
        let value = if let Some(units) = state.motion_view_key_units.get(&(scene, transition.id, track.target, track.property)) {
            let keys: Vec<_> = track.keys.iter().zip(units.iter()).map(|(&(time, value), unit)| (time, match unit {
                MotionDimensionUnit::Dp => value,
                MotionDimensionUnit::Px => value / state.effective_density(),
                MotionDimensionUnit::Sp => value * state.effective_font_scale(),
            })).collect();
            track.sample_with_keys(&keys, track.linear, baseline, baseline, progress)
        } else { track.sample(baseline, baseline, progress) };
        if track.property == MotionProperty::Elevation { elevation = value; } else { translation_z = value; }
        active = true;
    }
    let mut apply = |property, value| match property {
        MotionProperty::Elevation => { elevation = value; active = true; }
        MotionProperty::TranslationZ => { translation_z = value; active = true; }
        _ => {}
    };
    for track in transition.custom_tracks.iter().filter(|track| matching(track.target)) {
        if let Some(property) = nested_custom_property(track.name)
            && let Some(&value) = state.motion_custom_values.get(&(scene, node.id, track.name))
            && let Some(value) = nested_custom_value(value, property, state) { apply(property, value); }
    }
    for (&property, &value) in &animation.time_values {
        if let MotionProperty::Custom(name) = property {
            if let Some(property) = nested_custom_property(name)
                && let Some(value) = nested_custom_value(value, property, state) { apply(property, value); }
        } else { apply(property, value.channels()[0]); }
    }
    for track in transition.cycles.iter().filter(|track| matching(track.target)) {
        let property = match track.property { MotionProperty::Custom(name) => nested_custom_property(name), property => Some(property) };
        if let Some(property) = property {
            let value = track.sample(progress, state.effective_density(), state.effective_font_scale());
            if matches!(track.property, MotionProperty::Custom(_)) {
                if let Some(value) = nested_custom_value(MotionCustomValue::Float(value), property, state) { apply(property, value); }
            } else { apply(property, value); }
        }
    }
    active.then_some([elevation, translation_z])
}

/// Sample supported independent ViewTransition properties for a nested view.
pub(super) fn nested_independent_visual(node: &Node, bounds: Rect, state: &LayoutState) -> Option<(ViewTransformSpec, [f32; 2], f32)> {
    let scene = state.motion_collect_scene?;
    let animation = motion_independent_overlay(state, scene, node.id)?;
    let transition = animation.transition;
    let progress = motion_view_adjusted_progress(transition, node.id, transition.easing.sample_interpolator(animation.progress));
    let mut transform = node.view_transform().unwrap_or(ViewTransformSpec {
        tx_dp: 0.0, ty_dp: 0.0, sx: 1.0, sy: 1.0, rot_deg: 0.0, rot_x_deg: 0.0, rot_y_deg: 0.0,
        px: TransformPivot::Center, py: TransformPivot::Center,
    });
    let mut pivot = [transform.px.resolve(bounds.width, state), transform.py.resolve(bounds.height, state)];
    let mut alpha = node.view_alpha;
    if let Some((captured, captured_pivot, captured_alpha, runtime, density)) = animation.captured_nested {
        let current_runtime = state.view_translation.get(node.id).copied().unwrap_or([0.0; 2]);
        let authored = transform;
        transform = captured;
        transform.tx_dp *= density / state.effective_density();
        transform.ty_dp *= density / state.effective_density();
        if (runtime[0] - current_runtime[0]).abs() > 0.0001 { transform.tx_dp = authored.tx_dp; }
        if (runtime[1] - current_runtime[1]).abs() > 0.0001 { transform.ty_dp = authored.ty_dp; }
        pivot = captured_pivot;
        alpha = captured_alpha;
    }
    let mut path_rotation = None;
    for track in transition.keys.iter().filter(|track| track.target.is_empty() || track.target == node.id) {
        let baseline = match track.property {
            MotionProperty::Alpha => alpha,
            MotionProperty::Rotation => transform.rot_deg,
            MotionProperty::RotationX => transform.rot_x_deg,
            MotionProperty::RotationY => transform.rot_y_deg,
            MotionProperty::PathRotate => 0.0,
            MotionProperty::ScaleX => transform.sx,
            MotionProperty::ScaleY => transform.sy,
            MotionProperty::TranslationX => transform.tx_dp,
            MotionProperty::TranslationY => transform.ty_dp,
            MotionProperty::PivotX => pivot[0] / state.effective_density(),
            MotionProperty::PivotY => pivot[1] / state.effective_density(),
            _ => continue,
        };
        let value = if let Some(units) = state.motion_view_key_units.get(&(scene, transition.id, track.target, track.property)) {
            let keys: Vec<_> = track.keys.iter().zip(units.iter()).map(|(&(time, value), unit)| (time, match unit {
                MotionDimensionUnit::Dp => value,
                MotionDimensionUnit::Px => value / state.effective_density(),
                MotionDimensionUnit::Sp => value * state.effective_font_scale(),
            })).collect();
            track.sample_with_keys(&keys, track.linear, baseline, baseline, progress)
        } else { track.sample(baseline, baseline, progress) };
        match track.property {
            MotionProperty::Alpha => alpha = value,
            MotionProperty::Rotation => transform.rot_deg = value,
            MotionProperty::RotationX => transform.rot_x_deg = value,
            MotionProperty::RotationY => transform.rot_y_deg = value,
            MotionProperty::PathRotate => path_rotation = Some(value),
            MotionProperty::ScaleX => transform.sx = value,
            MotionProperty::ScaleY => transform.sy = value,
            MotionProperty::TranslationX => transform.tx_dp = value,
            MotionProperty::TranslationY => transform.ty_dp = value,
            MotionProperty::PivotX => pivot[0] = state.dp(value),
            MotionProperty::PivotY => pivot[1] = state.dp(value),
            _ => {}
        }
    }
    let mut apply_cycle = |property, value| match property {
        MotionProperty::Alpha => alpha = value,
        MotionProperty::Rotation => transform.rot_deg = value,
            MotionProperty::RotationX => transform.rot_x_deg = value,
            MotionProperty::RotationY => transform.rot_y_deg = value,
        MotionProperty::PathRotate => path_rotation = Some(value),
        MotionProperty::ScaleX => transform.sx = value,
        MotionProperty::ScaleY => transform.sy = value,
        MotionProperty::TranslationX => transform.tx_dp = value,
        MotionProperty::TranslationY => transform.ty_dp = value,
        MotionProperty::PivotX => pivot[0] = state.dp(value),
        MotionProperty::PivotY => pivot[1] = state.dp(value),
        _ => {}
    };
    for track in transition.custom_tracks.iter().filter(|track| track.target.is_empty() || track.target == node.id) {
        if let Some(property) = nested_custom_property(track.name)
            && let Some(&value) = state.motion_custom_values.get(&(scene, node.id, track.name))
            && let Some(value) = nested_custom_value(value, property, state)
        { apply_cycle(property, value); }
    }
    for (&property, &value) in &animation.time_values {
        if let MotionProperty::Custom(name) = property {
            if let Some(property) = nested_custom_property(name)
                && let Some(value) = nested_custom_value(value, property, state)
            { apply_cycle(property, value); }
        } else { apply_cycle(property, value.channels()[0]); }
    }
    for track in transition.cycles.iter().filter(|track| track.target.is_empty() || track.target == node.id) {
        let value = track.sample(progress, state.effective_density(), state.effective_font_scale());
        if let MotionProperty::Custom(name) = track.property {
            if let Some(property) = nested_custom_property(name)
                && let Some(value) = nested_custom_value(MotionCustomValue::Float(value), property, state)
            { apply_cycle(property, value); }
        } else { apply_cycle(track.property, value); }
    }
    if let Some(offset) = path_rotation {
        let tangent = animation.position_baseline.and_then(|(base, viewport)| {
            let track = transition.position_tracks.iter().find(|track| track.target.is_empty() || track.target == node.id)?;
            let [lo, hi] = motion_sample_span(progress, 0.0001);
            let sample = |t| track.sample(base, base, viewport, MotionPathArc::Unspecified, false, t);
            let before = sample(lo);
            let after = sample(hi);
            Some((after.y - before.y).atan2(after.x - before.x).to_degrees())
        }).unwrap_or(0.0);
        transform.rot_deg = tangent + offset;
        // AndroidX applies progress oscillators after spline and time-cycle
        // path rotation, so a rotation oscillator can replace that angle.
        if let Some(track) = transition.cycles.iter().find(|track|
            track.property == MotionProperty::Rotation && (track.target.is_empty() || track.target == node.id))
        {
            transform.rot_deg = track.sample(progress, state.effective_density(), state.effective_font_scale());
        }
    }
    Some((transform, pivot, alpha))
}

#[derive(Clone, Copy)]
pub(super) struct MotionViewDerivatives {
    layout: [f32; 4],
    transformed: [[f32; 2]; 3],
    layout_speed: [f32; 4],
    transformed_speed: [[f32; 2]; 3],
    rendered: MotionViewSample,
}

#[derive(Clone)]
pub(super) struct MotionDynamicStart {
    poses: HashMap<&'static str, MotionViewSample>,
    custom: HashMap<(&'static str, &'static str), MotionCustomValue>,
    easing: MotionEasing,
}

#[derive(Clone, Copy)]
pub(super) struct MotionViewSample {
    time: f64,
    parent: Rect,
    density: f32,
    rect: Rect,
    translation_px: [f32; 2],
    corners: [[f32; 2]; 3],
    visual: MotionChildVisual,
    independent: bool,
}

impl MotionViewSample {
    fn hit_bounds(self, state: &LayoutState) -> Rect {
        motion_hit_bounds(transformed_corners(self.rect, self.visual, state))
    }
}


fn motion_hit_bounds([origin, right, bottom]: [[f32; 2]; 3]) -> Rect {
    let opposite = [right[0] + bottom[0] - origin[0], right[1] + bottom[1] - origin[1]];
    let points = [origin, right, bottom, opposite];
    let extent = |axis: usize| {
        points.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), point| {
            (lo.min(point[axis]), hi.max(point[axis]))
        })
    };
    let (left, right) = extent(0);
    let (top, bottom) = extent(1);
    Rect { x: left, y: top, width: right - left, height: bottom - top }
}

// View.getHitRect truncates transformed local edges before offsetting them
// by the integer layout position. MotionEvent coordinates are also cast to int.
fn motion_direct_hit_contains(hit: Rect, layout: Rect, parent: Rect, pointer: [f32; 2]) -> bool {
    let left = (layout.x - parent.x).trunc() + (hit.x - layout.x).trunc();
    let top = (layout.y - parent.y).trunc() + (hit.y - layout.y).trunc();
    let right = (layout.x - parent.x).trunc() + (hit.x + hit.width - layout.x).trunc();
    let bottom = (layout.y - parent.y).trunc() + (hit.y + hit.height - layout.y).trunc();
    Rect { x: left, y: top, width: right - left, height: bottom - top }
        .contains([(pointer[0] - parent.x).trunc(), (pointer[1] - parent.y).trunc()])
}

fn motion_sample_span(progress: f32, step: f32) -> [f32; 2] {
    if (0.0..=1.0).contains(&progress) {
        [(progress - step).max(0.0), (progress + step).min(1.0)]
    } else {
        let step = step.max(progress.abs() * f32::EPSILON);
        [progress - step, progress + step]
    }
}

// MotionPaths.setView rounds each parent-relative edge independently before
// View.layout. Keep the underlying curve continuous for derivatives.
fn motion_layout_pixel_bounds(rect: Rect, parent: Rect) -> Rect {
    let x = rect.x - parent.x;
    let y = rect.y - parent.y;
    let left = (0.5 + x).trunc();
    let top = (0.5 + y).trunc();
    let right = (0.5 + x + rect.width).trunc();
    let bottom = (0.5 + y + rect.height).trunc();
    Rect { x: parent.x + left, y: parent.y + top, width: right - left, height: bottom - top }
}

fn motion_rect_derivative(a: Rect, b: Rect, delta: f32) -> [f32; 4] {
    [
        (b.x - a.x) / delta,
        (b.y - a.y) / delta,
        (b.width - a.width) / delta,
        (b.height - a.height) / delta,
    ]
}

fn motion_corner_derivative(
    a: [[f32; 2]; 3],
    b: [[f32; 2]; 3],
    delta: f32,
) -> [[f32; 2]; 3] {
    std::array::from_fn(|corner| {
        std::array::from_fn(|axis| (b[corner][axis] - a[corner][axis]) / delta)
    })
}

struct MotionGeometry<'a> {
    scene: MotionScene,
    quantizers: &'a [MotionQuantizer],
    child_path_arcs: &'a [(&'static str, MotionPathArc)],
    relative_targets: &'a [(&'static str, &'static str)],
    position_tracks: &'a [MotionPositionTrack],
    source_position_tracks: Option<&'a [MotionPositionTrack]>,
    owner: &'static str,
    selected_keys: &'a HashMap<(&'static str, &'static str), Vec<MotionPositionKey>>,
    selected_fits: &'a HashMap<(&'static str, &'static str), bool>,
    children: &'a [Node],
    end_children: &'a [Node],
    start_sizes: &'a HashMap<(&'static str, MotionSizeBound), MotionSizeValue>,
    end_sizes: &'a HashMap<(&'static str, MotionSizeBound), MotionSizeValue>,
    starts: &'a [Rect],
    ends: &'a [Rect],
    bounds: Rect,
}

impl MotionGeometry<'_> {
    fn child_progress(&self, index: usize, progress: f32, quantize: bool) -> f32 {
        let target = self.children[index].id;
        let track = self.position_tracks.iter().find(|track| track.target == target).copied();
        let source = self.source_position_tracks.and_then(|tracks| tracks.iter().find(|track| track.target == target));
        let mut track = track.or_else(|| source.map(|_| MotionPositionTrack { target, start_easing: None, linear: false, keys: &[] }));
        if let Some(track) = &mut track && self.source_position_tracks.is_some() {
            track.start_easing = source.and_then(|source| source.start_easing);
        }
        let progress = track.map_or(progress, |track| track.eased_progress_with_keys(
            self.selected_keys.get(&(self.owner, target)).map_or(track.keys, Vec::as_slice), progress));
        if quantize && let Some(entry) = self.quantizers.iter().find(|entry| entry.target == target) {
            return entry.sample(progress);
        }
        progress
    }

    fn position(&self, index: usize, t: f32, remaining: usize) -> Rect {
        let target = self.children[index].id;
        let mut a = self.starts[index];
        let mut b = self.ends[index];
        let anchor = (remaining > 0)
            .then(|| {
                self.relative_targets
                    .iter()
                    .find(|(child, _)| *child == target)
                    .and_then(|(_, anchor)| {
                        self.children.iter().position(|child| child.id == *anchor)
                    })
            })
            .flatten();
        if let Some(anchor) = anchor {
            let polar = |node: &Node, rect: Rect, reference: Rect, sizes: &HashMap<(&'static str, MotionSizeBound), MotionSizeValue>| {
                let dx = rect.x + rect.width * 0.5 - reference.x - reference.width * 0.5;
                let dy = rect.y + rect.height * 0.5 - reference.y - reference.height * 0.5;
                let circle = node.relative_rules.iter().find(|rule| rule.kind == RULE_CONSTRAINT_CIRCLE)
                    .and_then(|rule| parse_constraint_circle(rule.anchor));
                let has_circle = match sizes.get(&(node.id, MotionSizeBound::CircleTarget)) {
                    Some(MotionSizeValue::Anchor(target)) => target.is_some(),
                    _ => circle.is_some(),
                };
                let angle = if has_circle {
                    match sizes.get(&(node.id, MotionSizeBound::CircleAngle)) {
                        Some(MotionSizeValue::Angle(value)) => value.to_radians(),
                        _ => circle.map_or(0.0, |circle| circle.angle_deg.to_radians()),
                    }
                } else { dy.atan2(dx) + std::f32::consts::FRAC_PI_2 };
                Rect {
                    x: dx.hypot(dy),
                    y: angle,
                    ..rect
                }
            };
            a = polar(&self.children[index], a, self.starts[anchor], self.start_sizes);
            b = polar(&self.end_children[index], b, self.ends[anchor], self.end_sizes);
        }
        let mut arc = self.scene.path_arc;
        if matches!(arc, MotionPathArc::Unspecified)
            && let Some(&(_, child_arc)) = self
                .child_path_arcs
                .iter()
                .find(|(id, _)| *id == target)
        {
            arc = child_arc;
        }
        let mut rect = if let Some(track) = self
            .position_tracks
            .iter()
            .find(|track| track.target == target)
        {
            MotionPositionTrack { linear: self.selected_fits.get(&(self.owner, target)).copied().unwrap_or(track.linear), ..*track }
                .sample_with_keys(self.selected_keys.get(&(self.owner, target)).map_or(track.keys, Vec::as_slice),
                a, b, self.bounds, arc, anchor.is_some(), t)
        } else {
            let (x, y) = arc.position(a, b, t);
            Rect {
                x,
                y,
                width: (a.width + (b.width - a.width) * t).max(0.0),
                height: (a.height + (b.height - a.height) * t).max(0.0),
            }
        };
        if let Some(anchor) = anchor {
            let reference = self.position(anchor, t, remaining - 1);
            let (sin, cos) = rect.y.sin_cos();
            let radius = rect.x;
            rect.x = reference.x + reference.width * 0.5 + radius * sin - rect.width * 0.5;
            rect.y = reference.y + reference.height * 0.5 - radius * cos - rect.height * 0.5;
        }
        rect
    }
}

pub(super) fn sample(
    node: &Node,
    id: u64,
    bounds: Rect,
    state: &mut LayoutState,
    frame: &mut Frame<'_>,
) -> Option<(Vec<Rect>, Vec<MotionChildVisual>)> {
    let scene = state.effective_motion_scene(node.id)?;
    let active_start = state.motion_start_node(node.id).unwrap_or(node);
    let duration = state.motion_playback.get(node.id).and_then(|playback| playback.transition_duration_override)
        .or_else(|| state.motion_transition_duration(node.id))
        .unwrap_or(scene.duration);
    if node.children.len() != scene.end.children.len()
        || node.children.len() != active_start.children.len()
        || node.children.iter().zip(active_start.children).any(|(actual, start)| actual.id != start.id)
        || node
            .children
            .iter()
            .zip(scene.end.children)
            .any(|(start, end)| start.id != end.id)
    {
        return None;
    }
    let graph = state.motion_transitions.contains_key(node.id);
    state.remember_motion_click_state(node.id);
    let playback = state.motion_playback.entry(node.id).or_default();
    // A child's time cycle keeps AndroidX evaluate() running even after its
    // temporal interpolator clamped the displayed position to the goal.
    if playback.target.is_none() && playback.retained_display_progress.is_some()
        && playback.reported_target.is_some_and(|goal| goal != playback.progress) && playback.scene_time_cycles_running
        && !frame.reduced_motion()
        && let Some(profile) = playback.retained_touch_profile
    {
        let endpoint = match profile {
            MotionReleaseProfile::Decelerate(profile) => Some(profile.stop_position()),
            MotionReleaseProfile::Complete(profile) => Some(profile.sample(f64::INFINITY).0),
            MotionReleaseProfile::Spring(_) => playback.retained_spring_target,
        };
        if let Some(endpoint) = endpoint {
            playback.target = Some(endpoint);
            playback.release_profile = Some(profile);
        }
    }
    if let (Some(target), Some(mut profile)) = (playback.target, playback.release_profile) {
        let now = frame.time();
        let previous_progress = playback.progress;
        playback.retained_display_progress = None;
        let (progress, stopped) = match &mut profile {
            MotionReleaseProfile::Decelerate(deceleration) => {
                let (progress, bounded) = deceleration.bounded_sample(now);
                let stopped = now - deceleration.started
                    >= f64::from(deceleration.velocity.abs() / deceleration.acceleration);
                (progress, stopped || bounded)
            }
            MotionReleaseProfile::Complete(completion) => completion.sample(now),
            MotionReleaseProfile::Spring(spring) => {
                let result = spring.advance(now, target);
                playback.spring_velocity = spring.velocity;
                result
            },
        };
        playback.release_interpolator_velocity = Some(match profile {
            MotionReleaseProfile::Decelerate(deceleration) => deceleration.velocity(now),
            MotionReleaseProfile::Complete(completion) => completion.androidx_velocity(now),
            MotionReleaseProfile::Spring(_) => 0.0,
        });
        playback.retained_touch_profile = Some(profile);
        let crossed_deceleration_goal = if !frame.reduced_motion()
            && matches!(profile, MotionReleaseProfile::Decelerate(_))
            && let Some(goal) = playback.reported_target
        {
            let crossed = if goal > previous_progress { progress >= goal }
                else { progress <= goal };
            crossed.then_some(goal)
        } else { None };
        let hit_running_stoplogic_goal = !frame.reduced_motion() && !stopped
            && matches!(profile, MotionReleaseProfile::Complete(_) | MotionReleaseProfile::Spring(_))
            && progress == playback.reported_target.unwrap_or(target);
        let crossed_early_stoplogic_goal = if !frame.reduced_motion() && !stopped
            && let MotionReleaseProfile::Complete(completion) = profile
            && completion.androidx_is_stopped(now)
            && let Some(goal) = playback.reported_target
        {
            let position = completion.androidx_bounded_position(now, progress);
            let crossed = if goal > previous_progress { position >= goal } else { position <= goal };
            crossed.then_some((goal, position))
        } else { None };
        if hit_running_stoplogic_goal {
            // AndroidX's next evaluate() sees last position equal to its goal;
            // without a time cycle it no longer samples the interpolator.
            playback.progress = progress;
            playback.target = None;
            playback.release_profile = None;
            playback.retained_display_progress = playback.reported_target;
        } else if let Some((goal, position)) = crossed_early_stoplogic_goal {
            // StopLogic can report stopped before its final stage. AndroidX
            // then clamps the displayed position but keeps the sampled one.
            playback.progress = position;
            playback.target = None;
            playback.release_profile = None;
            playback.retained_display_progress = Some(goal);
        } else if let Some(goal) = crossed_deceleration_goal {
            // The deceleration interpolator reports its sampled position,
            // while evaluate() clamps the position used to draw children.
            playback.progress = progress;
            playback.target = None;
            playback.release_profile = None;
            playback.retained_display_progress = Some(goal);
        } else if !frame.reduced_motion() && stopped
            && matches!(profile, MotionReleaseProfile::Decelerate(_))
        {
            playback.progress = progress;
            if progress != playback.reported_target.unwrap_or(target) {
                // A boundary or a zero-velocity sample can leave the goal
                // unmet. AndroidX's keep-animating path evaluates again.
                playback.release_profile = Some(profile);
                frame.wake_at(now + 1.0 / 60.0);
            } else {
                playback.target = None;
                playback.release_profile = None;
            }
        } else if !frame.reduced_motion() && stopped
            && let MotionReleaseProfile::Complete(completion) = profile
        {
            let position = completion.androidx_bounded_position(now, progress);
            let goal = playback.reported_target.unwrap_or(target);
            let crossed = if goal > previous_progress { position >= goal } else { position <= goal };
            playback.progress = position;
            if completion.androidx_is_stopped(now) && crossed {
                playback.target = None;
                playback.release_profile = None;
                if goal != position {
                    playback.reported_target = Some(goal);
                    playback.retained_display_progress = Some(goal);
                }
            } else if position != goal {
                // The engine can keep evaluating after its path ends, including
                // when float rounding leaves its endpoint just short of goal.
                playback.release_profile = Some(profile);
                frame.wake_at(now + 1.0 / 60.0);
            } else {
                playback.target = None;
                playback.release_profile = None;
            }
        } else if frame.reduced_motion() || stopped {
            playback.progress = if !frame.reduced_motion() && matches!(profile, MotionReleaseProfile::Decelerate(_)) { progress } else { target };
            playback.target = None;
            playback.release_profile = None;
            let reference_stopped = match profile {
                MotionReleaseProfile::Complete(completion) => completion.androidx_is_stopped(now),
                MotionReleaseProfile::Spring(_) => stopped,
                MotionReleaseProfile::Decelerate(_) => false,
            };
            if !frame.reduced_motion() && reference_stopped
                && let Some(goal) = playback.reported_target
            {
                let direction = (goal - previous_progress).signum();
                if direction > 0.0 && target >= goal || direction <= 0.0 && target <= goal {
                    // AndroidX retains the sampled StopLogic position for
                    // getProgress(), but interpolates children at the goal.
                    playback.retained_display_progress = Some(goal);
                }
            }
        } else {
            playback.release_profile = Some(profile);
            playback.progress = match profile {
                MotionReleaseProfile::Spring(_) => progress,
                MotionReleaseProfile::Complete(completion) => completion.androidx_bounded_position(now, progress),
                MotionReleaseProfile::Decelerate(_) => progress,
            };
            frame.wake_at(now + 1.0 / 60.0);
        }
    } else if let Some(target) = playback.target {
        let now = frame.time();
        let elapsed = playback
            .last_tick
            .replace(now)
            .map_or(0.0, |prior| (now - prior).max(0.0));
        let distance = target - playback.progress;
        let step = (elapsed / duration) as f32;
        if frame.reduced_motion() || duration <= 0.0 || distance.abs() <= step {
            playback.progress = target;
            playback.target = None;
            playback.last_tick = None;
        } else {
            playback.progress += step.copysign(distance);
            frame.wake_at(now + 1.0 / 60.0);
        }
    }
    // AndroidX retains mKeepAnimating when a temporal profile ends short of
    // its goal. Keep scheduling until a later seek or transition changes it,
    // even when the retained interpolator has stopped moving.
    if !frame.reduced_motion() && playback.target.is_none()
        && playback.reported_target.is_some_and(|goal| goal != playback.progress)
        && playback.retained_display_progress.is_none()
        && matches!(playback.retained_touch_profile,
            Some(MotionReleaseProfile::Complete(_) | MotionReleaseProfile::Decelerate(_) | MotionReleaseProfile::Spring(_)))
    {
        frame.wake_at(frame.time() + 1.0 / 60.0);
    }
    if !graph
        && playback.target.is_none()
        && !playback.auto_disabled
        && playback.drag.is_none()
        && let Some((destination, jump)) = scene.auto_transition.at_endpoint(playback.progress)
    {
        playback.reported_target = None;
        if jump || frame.reduced_motion() || duration <= 0.0 {
            playback.progress = destination;
        } else {
            playback.target = Some(destination);
            playback.last_tick = Some(frame.time());
            frame.wake_at(frame.time() + 1.0 / 60.0);
        }
    }
    let now = frame.time();
    playback.sample_velocity = playback
        .last_sample
        .replace((now, playback.progress))
        .filter(|&(prior, _)| now > prior)
        .map_or(0.0, |(prior, progress)| {
            ((f64::from(playback.progress - progress)) / (now - prior)) as f32
        });
    let mut progress_is_interpolated = playback.progress_is_interpolated;
    let mut progress = if playback.target.is_none() && playback.reported_target.is_some() {
        playback.retained_display_progress.unwrap_or(playback.progress)
    } else { playback.progress };
    let mut playback_rate = playback.sample_velocity;
    let mut scene = scene;
    if let Some(dynamic) = state.motion_dynamic_starts.get(node.id) {
        // AndroidX's unknown-start model has no start ConstraintSet, so its
        // MotionController has no start animateRelativeTo reference.
        scene.easing = dynamic.easing;
        scene.relative_targets = &[];
        scene.quantizers = &[];
        scene.pivot_targets = &[];
        scene.child_path_arcs = &[];
        scene.stagger_weights = &[];
    }
    let dynamic_position_tracks: Vec<_> = if state.motion_dynamic_starts.contains_key(node.id) {
        scene.position_tracks.iter().map(|track| MotionPositionTrack { start_easing: None, ..*track }).collect()
    } else { Vec::new() };
    let resting_progress = progress;
    let fallback_pivot_targets = if resting_progress == 0.0 {
        scene.pivot_targets
    } else {
        state.motion_transitions.get(node.id).and_then(|(edges, active)| {
            let current = edges[*active].end_state;
            edges.iter().find(|edge| edge.start_state == current).map(|edge| edge.scene.pivot_targets)
        }).unwrap_or(&[])
    };
    let temporary_pivot_targets = state.motion_graph_current_state(node.id).and_then(|current| {
        let concrete = state.motion_selected_tag_set(node.id, current);
        state.motion_set_pivot_targets.get(&(node.id, concrete)).copied()
    }).unwrap_or(fallback_pivot_targets);
    let mut temporary_custom_entries = Vec::new();
    let mut temporary_keys = Vec::new();
    let mut temporary_key_sources = Vec::new();
    let mut temporary_cycles = Vec::new();
    let mut temporary_time_cycles = Vec::new();
    let mut temporary_positions = Vec::new();
    let mut temporary_custom_values = Vec::new();
    state.record_motion_progress(node.id);
    let mut edits = state.motion_runtime_endpoints(node.id);
    let mut temporary_trigger_events = Vec::new();
    let mut completed_temporary_triggers = Vec::new();
    let mut completed_temporary_entries = Vec::new();
    let mut completed_temporary_custom_values = Vec::new();
    let mut completed_temporary_time_values = Vec::new();
    let completion_density = state.effective_density();
    let completion_font_scale = state.effective_font_scale();
    let keep_finished = state.motion_playback.get(node.id).is_some_and(|p|
        p.completed_temporary_duration.is_some() && p.target.is_none() && p.drag.is_none() && p.nested_scroll.is_none())
        && !state.motion_set_animations.contains_key(node.id);
    let mut retained_temporary = state.motion_finished_temporary.remove(node.id).filter(|_| keep_finished);
    if let Some(animation) = &mut retained_temporary {
        completed_temporary_entries.extend_from_slice(&animation.view_transitions);
        completed_temporary_triggers.clone_from(&animation.triggers);
        for &key in animation.old_custom.keys().chain(animation.new_custom.keys()) {
            if completed_temporary_custom_values.iter().any(|(target, name, _, _)| (*target, *name) == key) { continue; }
            completed_temporary_custom_values.push((key.0, key.1, animation.old_custom.get(&key).copied(), animation.new_custom.get(&key).copied()));
        }
        for entry in &animation.view_transitions {
            for &track in entry.time_cycles.iter().filter(|track| track.target.is_empty() || track.target == entry.target) {
                let phase = animation.time_phases.entry((entry.target, track.property)).or_default();
                let value = phase.sample(track, 1.0, frame, completion_density, completion_font_scale);
                completed_temporary_time_values.push((entry.target, track.property, value));
            }
        }
    }
    if let Some(animation) = state.motion_set_animations.get_mut(node.id) {
        let now = frame.time();
        let start = *animation.started.get_or_insert(now);
        let elapsed = (now - start).max(0.0);
        let completed = frame.reduced_motion() || elapsed >= animation.duration;
        let progress = if completed { 1.0 } else { (elapsed / animation.duration) as f32 };
        // MotionLayout skips its interpolator on the frame that reaches the
        // goal, so triggers see the endpoint even for a non-unit spline.
        let sample = if completed { 1.0 } else { animation.easing.sample_interpolator(progress) };
        for (trigger, tracker) in &mut animation.triggers {
            if trigger.collision.is_some() { continue; }
            let sample = animation.view_transitions.iter().find(|entry| entry.target == trigger.target)
                .map_or(sample, |entry| motion_view_adjusted_progress(*entry, trigger.target, sample));
            let [cross, positive, negative] = tracker.evaluate(*trigger, sample);
            if cross || positive || negative {
                temporary_trigger_events.push(MotionTriggerEvent { scene: node.id, trigger: *trigger, progress: sample, cross, positive, negative });
            }
        }
        state.record_motion_set_animation_progress(node.id, progress, completed, now);
    }
    if let Some(animation) = state.motion_set_animations.get_mut(node.id) {
        let now = frame.time();
        let start = *animation.started.get_or_insert(now);
        let elapsed = (now - start).max(0.0);
        if frame.reduced_motion() || elapsed >= animation.duration {
            let completed_duration = animation.duration;
            completed_temporary_triggers = std::mem::take(&mut animation.triggers);
            let completed = std::mem::take(&mut animation.view_transitions);
            completed_temporary_entries.extend_from_slice(&completed);
            for entry in &completed {
                for &track in entry.time_cycles.iter().filter(|track| track.target.is_empty() || track.target == entry.target) {
                    let phase = animation.time_phases.entry((entry.target, track.property)).or_default();
                    let value = phase.sample(track, 1.0, frame, completion_density, completion_font_scale);
                    completed_temporary_time_values.push((entry.target, track.property, value));
                }
            }
            for &key in animation.old_custom.keys().chain(animation.new_custom.keys()) {
                if completed_temporary_custom_values.iter().any(|(target, name, _, _)| (*target, *name) == key) { continue; }
                completed_temporary_custom_values.push((key.0, key.1, animation.old_custom.get(&key).copied(), animation.new_custom.get(&key).copied()));
            }
            let mut retained = animation.clone();
            retained.triggers.clone_from(&completed_temporary_triggers);
            retained.view_transitions.clone_from(&completed_temporary_entries);
            retained_temporary = Some(retained);
            state.motion_set_animations.remove(node.id);
            state.motion_playback.entry(node.id).or_default().completed_temporary_duration = Some(completed_duration);
            for transition in completed {
                state.finish_motion_view_transition(node.id, transition);
            }
            frame.wake_at(now + 1.0 / 60.0);
        } else {
            progress = (elapsed / animation.duration) as f32;
            playback_rate = animation.duration.recip() as f32;
            progress_is_interpolated = false;
            edits = [Some(animation.old.clone()), Some(animation.new.clone())];
            for &key in animation.old_custom.keys().chain(animation.new_custom.keys()) {
                if temporary_custom_values.iter().any(|(target, name, _, _)| (*target, *name) == key) { continue; }
                temporary_custom_values.push((key.0, key.1, animation.old_custom.get(&key).copied(), animation.new_custom.get(&key).copied()));
            }
            temporary_custom_entries.extend_from_slice(&animation.view_transitions);
            for entry in &animation.view_transitions {
                if let Some(track) = entry
                    .position_tracks
                    .iter()
                    .find(|track| track.target.is_empty() || track.target == entry.target)
                {
                    temporary_positions.push(MotionPositionTrack {
                        target: entry.target,
                        ..*track
                    });
                }
                temporary_time_cycles.extend(
                    entry
                        .time_cycles
                        .iter()
                        .filter(|key| key.target.is_empty() || key.target == entry.target)
                        .map(|&key| MotionCycleTrack {
                            target: entry.target,
                            ..key
                        }),
                );
                temporary_cycles.extend(
                    entry
                        .cycles
                        .iter()
                        .filter(|key| key.target.is_empty() || key.target == entry.target)
                        .map(|&key| MotionCycleTrack {
                            target: entry.target,
                            ..key
                        }),
                );
                for &key in entry.keys.iter().filter(|key| key.target.is_empty() || key.target == entry.target) {
                    temporary_key_sources.push((entry.id, key.target));
                    temporary_keys.push(MotionPropertyTrack { target: entry.target, ..key });
                }
            }
            scene = MotionScene {
                easing: animation.easing,
                path_arc: animation.path_arc,
                child_path_arcs: &[],
                stagger: 0.0,
                stagger_weights: &[],
                property_tracks: &[],
                cycles: &[],
                time_cycles: &[],
                position_tracks: &[],
                key_triggers: &[],
                pivot_targets: temporary_pivot_targets,
                path_rotations: &[],
                quantizers: &[],
                relative_targets: &[],
                ..scene
            };
            frame.wake_at(now + 1.0 / 60.0);
        }
    }
    for event in temporary_trigger_events {
        if state.motion_trigger_events.len() == 256 { state.motion_trigger_events.pop_front(); }
        state.motion_trigger_events.push_back(event);
        for (fired, transition) in [event.negative, event.positive, event.cross].into_iter().zip(event.trigger.view_transitions) {
            if fired && let Some(transition) = transition
                && state.run_motion_view_transition_on(node.id, transition, Some(&[event.trigger.receiver]), false) {
                frame.wake_at(frame.time() + 1.0 / 60.0);
            }
        }
    }
    let (native_start, native_end) = if let Some(animation) = state.motion_set_animations.get(node.id) {
        (animation.old_native.clone(), animation.new_native.clone())
    } else if let Some((edges, active)) = state.motion_transitions.get(node.id) {
        let edge = edges[*active];
        (state.motion_set_native_values(node.id, edge.start_state), state.motion_set_native_values(node.id, edge.end_state))
    } else {
        (HashMap::new(), HashMap::new())
    };
    let (start_biases, end_biases) = if let Some(animation) = state.motion_set_animations.get(node.id) {
        (animation.old_biases.clone(), animation.new_biases.clone())
    } else if let Some((edges, active)) = state.motion_transitions.get(node.id) {
        let edge = edges[*active];
        (state.motion_set_bias_values(node.id, edge.start_state), state.motion_set_bias_values(node.id, edge.end_state))
    } else {
        (HashMap::new(), HashMap::new())
    };
    let (start_percents, end_percents) = if let Some(animation) = state.motion_set_animations.get(node.id) {
        (animation.old_percents.clone(), animation.new_percents.clone())
    } else if let Some((edges, active)) = state.motion_transitions.get(node.id) {
        let edge = edges[*active];
        (state.motion_set_percent_values(node.id, edge.start_state), state.motion_set_percent_values(node.id, edge.end_state))
    } else {
        (HashMap::new(), HashMap::new())
    };
    let (start_ratios, end_ratios) = if let Some(animation) = state.motion_set_animations.get(node.id) {
        (animation.old_ratios.clone(), animation.new_ratios.clone())
    } else if let Some((edges, active)) = state.motion_transitions.get(node.id) {
        let edge = edges[*active];
        (state.motion_set_ratio_values(node.id, edge.start_state), state.motion_set_ratio_values(node.id, edge.end_state))
    } else {
        (HashMap::new(), HashMap::new())
    };
    let (start_sizes, end_sizes) = if let Some(animation) = state.motion_set_animations.get(node.id) {
        (animation.old_size_bounds.clone(), animation.new_size_bounds.clone())
    } else if let Some((edges, active)) = state.motion_transitions.get(node.id) {
        let edge = edges[*active];
        (state.motion_set_size_values(node.id, edge.start_state), state.motion_set_size_values(node.id, edge.end_state))
    } else { (HashMap::new(), HashMap::new()) };
    let dynamic_pivots = if state.motion_dynamic_starts.contains_key(node.id) {
        Some(HashMap::new())
    } else if let Some(animation) = state.motion_set_animations.get(node.id) {
        Some(animation.old_pivots.clone())
    } else if let Some((edges, active)) = state.motion_transitions.get(node.id) {
        let edge = edges[*active];
        let start = edge.start_state;
        (state.motion_runtime_set_pivots.contains_key(&(node.id, start))
            || state.motion_inserted_set_bases.contains_key(&(node.id, edge.end_state))
            || state.motion_all_set_pivot_deltas.keys().any(|(owner, _)| *owner == node.id))
            .then(|| state.motion_set_pivot_values(node.id, start))
    } else { None };
    let t = if progress_is_interpolated {
        progress
    } else if state.motion_set_animations.contains_key(node.id) {
        scene.easing.sample_interpolator(progress)
    } else {
        scene.easing.sample(progress)
    };
    let start_children = edits[0].as_deref().unwrap_or_else(||
        state.motion_start_node(node.id).map_or(node.children, |start| start.children));
    let end_children = edits[1].as_deref().unwrap_or(scene.end.children);
    let metrics = frame.ui.text_metrics;
    let active_edge = state.motion_transitions.get(node.id).map(|(_, active)| *active);
    let variants = state.motion_playback.get(node.id).map_or((0, 0), |playback| playback.responsive_slots);
    let temporary = state.motion_set_animations.contains_key(node.id);
    // ViewTransition's temporary Transition inherits the MotionScene default,
    // rather than the policy of the previously selected graph edge.
    let policy_edge = if temporary { None } else { active_edge };
    let policy = state.motion_layout_policies.get(&(node.id, policy_edge))
        .or_else(|| state.motion_layout_policies.get(&(node.id, None)))
        .copied().unwrap_or(MotionLayoutPolicy::IgnoreRequest);
    let cache_enabled = policy != MotionLayoutPolicy::HonorRequest
        && !state.motion_dynamic_starts.contains_key(node.id);
    let measure_dirty = state.motion_wrap_available.borrow().iter().any(|((owner, _), (_, dirty))| *owner == node.id && *dirty);
    let cached = if cache_enabled && !measure_dirty && progress > 0.0 && progress < 1.0 {
        state.motion_layout_bounds_cache.get(node.id).filter(|cached|
            cached.bounds == bounds && cached.parent == id && cached.edge == active_edge && cached.temporary == temporary
                && cached.variants == variants && cached.density == state.density
                && cached.font_scale == state.font_scale && cached.metrics == metrics && cached.rtl == state.rtl
                && !cached.measure_during_transition
                && cached.starts.len() == start_children.len() && cached.ends.len() == end_children.len())
            .map(|cached| (cached.starts.clone(), cached.ends.clone()))
    } else { None };
    let solve = |children, biases, percents, ratios, sizes| {
        constraint_positions_for_children_with_overrides(children, id, bounds, state, metrics, false, false, Some(biases), Some(percents), Some(ratios), Some(sizes))
    };
    let reused_cache = cached.is_some();
    let (mut starts, ends) = cached.unwrap_or_else(|| (
        solve(start_children, &start_biases, &start_percents, &start_ratios, &start_sizes),
        solve(end_children, &end_biases, &end_percents, &end_ratios, &end_sizes)));
    if cache_enabled {
        let wrap_width = matches!(node.width, Size::Wrap);
        let wrap_height = matches!(node.height, Size::Wrap);
        let measure_during_transition = if !reused_cache && (wrap_width || wrap_height) {
            let wrap_bounds = Rect { x: 0.0, y: 0.0, width: bounds.width,
                height: if wrap_height { 1_000_000.0 } else { bounds.height } };
            let wrap_extent = |children: &[Node], biases, percents, ratios, sizes| {
                let positions = constraint_positions_for_children_with_overrides(children, id, wrap_bounds, state, metrics,
                    wrap_width, wrap_height, Some(biases), Some(percents), Some(ratios), Some(sizes));
                let visibilities = constraint_group_visibilities(children, state);
                let (_, claimed) = resolve_constraint_placeholders(children, state);
                positions.iter().enumerate().filter(|(index, _)| visibilities[*index] != Visibility::Gone
                    && !is_constraint_helper(&children[*index]) && claimed[*index].is_none())
                    .fold([0.0_f32; 2], |mut extent, (index, rect)| {
                        let margin = children[index].resolved_margin(state);
                        let right = if state.rtl { wrap_bounds.width - (rect.x - margin[0]) }
                            else { rect.x + rect.width + margin[2] };
                        extent[0] = extent[0].max(right);
                        extent[1] = extent[1].max(rect.y + rect.height + margin[3]);
                        extent
                    })
            };
            let start = wrap_extent(start_children, &start_biases, &start_percents, &start_ratios, &start_sizes);
            let end = wrap_extent(end_children, &end_biases, &end_percents, &end_ratios, &end_sizes);
            (wrap_width && (start[0]-end[0]).abs() > 0.01) || (wrap_height && (start[1]-end[1]).abs() > 0.01)
        } else { false };
        state.motion_layout_bounds_cache.insert(node.id, MotionLayoutBoundsCache {
            bounds, parent: id, edge: active_edge, temporary, variants, density: state.density, font_scale: state.font_scale, metrics,
            rtl: state.rtl, measure_during_transition, starts: starts.clone(), ends: ends.clone(),
        });
        for ((owner, _), (_, dirty)) in state.motion_wrap_available.borrow_mut().iter_mut() {
            if *owner == node.id { *dirty = false; }
        }
    }
    if let Some(dynamic) = state.motion_dynamic_starts.get(node.id) {
        for (index, child) in start_children.iter().enumerate() {
            if let Some(pose) = dynamic.poses.get(child.id) {
                starts[index] = Rect { x: pose.rect.x + pose.translation_px[0], y: pose.rect.y + pose.translation_px[1], ..pose.rect };
            }
        }
    }
    let position_tracks = if temporary_positions.is_empty() {
        if state.motion_dynamic_starts.contains_key(node.id) { &dynamic_position_tracks } else { scene.position_tracks }
    } else {
        &temporary_positions
    };
    let selected_position_keys = if temporary_positions.is_empty() {
        state.motion_position_selected_keys.clone()
    } else { HashMap::new() };
    let selected_position_fits = if temporary_positions.is_empty() {
        state.motion_position_selected_fits.clone()
    } else { HashMap::new() };
    let source_position_tracks = if let Some(animation) = state.motion_set_animations.get(node.id) {
        Some(animation.old_source_config.position_tracks.clone())
    } else if state.motion_dynamic_starts.contains_key(node.id) || !temporary_positions.is_empty() { None } else {
        state.motion_transitions.get(node.id).and_then(|(edges, active)| state.motion_inserted_edge_source_config.get(&(node.id, *active))
            .or_else(|| state.motion_runtime_set_source_config.get(&(node.id, edges[*active].start_state)))).map(|config| config.position_tracks.clone())
    };
    let quantizer_override = if let Some(animation) = state.motion_set_animations.get(node.id) {
        animation.old_source_config.quantizer_override.clone()
    } else if state.motion_dynamic_starts.contains_key(node.id) { None }
        else { state.motion_quantizer_override(node.id) };
    let quantizers = quantizer_override.as_deref().unwrap_or_else(||
        state.motion_set_animations.get(node.id)
            .map_or(scene.quantizers, |animation| animation.old_source_config.quantizers));
    let arc_override = if let Some(animation) = state.motion_set_animations.get(node.id) {
        animation.old_source_config.child_path_arc_override.clone()
    } else if state.motion_dynamic_starts.contains_key(node.id) { None }
        else { state.motion_child_arc_override(node.id) };
    let relative_override = if let Some(animation) = state.motion_set_animations.get(node.id) {
        animation.old_source_config.relative_override.clone()
    } else if state.motion_dynamic_starts.contains_key(node.id) { None }
        else { state.motion_relative_override(node.id) };
    let relative_targets = relative_override.as_deref().unwrap_or_else(||
        state.motion_set_animations.get(node.id)
            .map_or(scene.relative_targets, |animation| animation.old_source_config.relative_targets));
    let geometry = MotionGeometry {
        scene,
        quantizers,
        child_path_arcs: arc_override.as_deref().unwrap_or_else(||
            state.motion_set_animations.get(node.id)
                .map_or(scene.child_path_arcs, |animation| animation.old_source_config.child_path_arcs)),
        relative_targets,
        position_tracks,
        source_position_tracks: source_position_tracks.as_deref(),
        owner: node.id,
        selected_keys: &selected_position_keys,
        selected_fits: &selected_position_fits,
        children: start_children,
        end_children,
        start_sizes: &start_sizes,
        end_sizes: &end_sizes,
        starts: &starts,
        ends: &ends,
        bounds,
    };
    let position = |index, t| geometry.position(index, t, node.children.len());
    let stagger_override = if state.motion_set_animations.contains_key(node.id) { None } else { state.motion_stagger_override(node.id) };
    let adjusted_progress = |t| {
        let mut values = vec![t; node.children.len()];
        if state.motion_dynamic_starts.contains_key(node.id) {
            stagger_unknown_start(scene.stagger, &ends, &mut values);
        } else {
            stagger_progress(scene, stagger_override.as_deref(), &ends, &mut values);
        }
        for (index, progress) in values.iter_mut().enumerate() {
            *progress = geometry.child_progress(index, *progress, true);
        }
        values
    };
    let captured_negative_stagger = state.motion_dynamic_starts.contains_key(node.id) && scene.stagger < 0.0;
    let at_sampled_endpoint = (progress == 0.0 || progress == 1.0) && t == progress;
    let child_progress = if at_sampled_endpoint && !captured_negative_stagger {
        start_children.iter().enumerate().map(|(index, child)| {
            if quantizers.iter().any(|entry| entry.target == child.id)
                || position_tracks.iter().any(|track| track.target == child.id) {
                geometry.child_progress(index, t, true)
            } else { t }
        }).collect()
    } else {
        adjusted_progress(t)
    };
    let [lo, hi] = motion_sample_span(t, 0.001);
    let easing_slope = if progress_is_interpolated {
        1.0
    } else {
        let start = (progress - 0.001).max(0.0);
        let end = (progress + 0.001).min(1.0);
        let sample = |value| if state.motion_set_animations.contains_key(node.id) {
            scene.easing.sample_interpolator(value)
        } else {
            scene.easing.sample(value)
        };
        (sample(end) - sample(start)) / (end - start)
    };
    let before = adjusted_progress(lo);
    let after = adjusted_progress(hi);
    let sample_positions = |progress: &[f32]| {
        progress.iter().enumerate().map(|(index, &t)| position(index, t)).collect::<Vec<_>>()
    };
    let mut positions = if at_sampled_endpoint && !captured_negative_stagger {
        let mut positions = if progress == 0.0 { starts.clone() } else { ends.clone() };
        for (index, child) in start_children.iter().enumerate() {
            if quantizers.iter().any(|entry| entry.target == child.id)
                || position_tracks.iter().any(|track| track.target == child.id) {
                positions[index] = position(index, child_progress[index]);
            }
        }
        positions
    } else {
        sample_positions(&child_progress)
    };
    let round_to_view_edges = node.relative_rules.iter().any(|rule| rule.kind == RULE_MOTION_LAYOUT_PIXEL_BOUNDS);
    let layout_position = |rect| {
        if round_to_view_edges { motion_layout_pixel_bounds(rect, bounds) } else { rect }
    };
    if round_to_view_edges {
        for rect in &mut positions {
            *rect = layout_position(*rect);
        }
    }
    state
        .motion_custom_values
        .retain(|(scene, _, _), _| *scene != node.id);
    let has_temporary_custom_entries = !temporary_custom_entries.is_empty();
    let mut custom_tracks = scene.custom_tracks.to_vec();
    if let Some((edges, active)) = state.motion_transitions.get(node.id) {
        let edge = edges[*active];
        let start = state.motion_runtime_set_custom.get(&(node.id, edge.start_state));
        let end = state.motion_runtime_set_custom.get(&(node.id, edge.end_state));
        let inserted = state.motion_inserted_set_bases.contains_key(&(node.id, edge.start_state))
            || state.motion_inserted_set_bases.contains_key(&(node.id, edge.end_state));
        let all_states = state.motion_all_set_custom_deltas.keys().any(|(owner, _, _)| *owner == node.id);
        if start.is_some() || end.is_some() || all_states {
            let start_values = state.motion_set_custom_values(node.id, edge.start_state);
            let end_values = state.motion_set_custom_values(node.id, edge.end_state);
            for track in &mut custom_tracks {
                let key = (track.target, track.name);
                if start.is_some() || all_states || inserted { track.start = start_values.get(&key).copied(); }
                if end.is_some() || all_states || inserted { track.end = end_values.get(&key).copied(); }
            }
            let extra_start = if start.is_some() || all_states || inserted { Some(&start_values) } else { None };
            let extra_end = if end.is_some() || all_states || inserted { Some(&end_values) } else { None };
            for &key in extra_start.into_iter().chain(extra_end).flat_map(|values| values.keys()) {
                if !custom_tracks.iter().any(|track| (track.target, track.name) == key) {
                    custom_tracks.push(MotionCustomTrack { target: key.0, name: key.1,
                        start: start_values.get(&key).copied(),
                        end: end_values.get(&key).copied(), linear: false, keys: &[] });
                }
            }
        }
    }
    if state.motion_dynamic_starts.contains_key(node.id) {
        // AndroidX's View-based current-state capture has no custom endpoint
        // attributes, even when the chosen template has keyed custom values.
        for track in &mut custom_tracks { track.start = None; }
    }
    let selected_custom_keys = state.motion_custom_selected_keys.clone();
    let custom_has_keys = |track: &MotionCustomTrack| selected_custom_keys.get(&(node.id, track.target, track.name))
        .map_or(!track.keys.is_empty(), |selected| !selected.keys.is_empty());
    let sample_custom = |track: &MotionCustomTrack, progress, density, font_scale| {
        selected_custom_keys.get(&(node.id, track.target, track.name)).map_or_else(
            || track.sample(progress, density, font_scale),
            |selected| track.sample_with_keys(&selected.keys, selected.linear, progress, density, font_scale))
    };
    for track in &custom_tracks {
        if let Some(index) = node
            .children
            .iter()
            .position(|child| child.id == track.target)
            && let Some(value) = sample_custom(track, if !has_temporary_custom_entries {
                child_progress[index]
            } else {
                resting_progress
            }, state.effective_density(), state.effective_font_scale())
        {
            state
                .motion_custom_values
                .insert((node.id, track.target, track.name), value);
        }
    }
    let temporary_keyed_custom: Vec<_> = temporary_custom_entries.iter().flat_map(|entry| {
        entry.custom_tracks.iter().filter(|track| !track.keys.is_empty()
            && (track.target.is_empty() || track.target == entry.target))
            .map(move |track| (entry.target, track.name))
    }).collect();
    for &(target, name, start, end) in &temporary_custom_values {
        let track = MotionCustomTrack { target, name, start, end, linear: false, keys: &[] };
        if let Some(value) = track.sample(t, state.effective_density(), state.effective_font_scale()) {
            state.motion_custom_values.insert((node.id, target, name), value);
        }
    }
    for entry in temporary_custom_entries {
        if let Some(index) = node
            .children
            .iter()
            .position(|child| child.id == entry.target)
        {
            state.sample_view_custom_tracks(node.id, entry, child_progress[index], Some(&temporary_custom_values));
        }
    }
    let density = state.effective_density();
    let font_scale = state.effective_font_scale();
    let selected_time_cycle_keys = state.motion_time_cycle_selected_keys.clone();
    let mut time_values: Vec<_> = scene
        .time_cycles
        .iter()
        .filter_map(|&track| {
            let child = node
                .children
                .iter()
                .position(|child| child.id == track.target)?;
            let selected = selected_time_cycle_keys.get(&(node.id, track.target, track.property));
            if selected.is_some_and(|selected| selected.keys.is_empty()) { return None; }
            let phase = state
                .motion_time_phases
                .entry((node.id, track.target, track.property))
                .or_default();
            let value = if let Some(selected) = selected {
                phase.sample_with_keys(track, &selected.keys, Some(&selected.units), selected.wave, selected.linear,
                    child_progress[child], frame, density, font_scale)
            } else { phase.sample(track, child_progress[child], frame, density, font_scale) };
            Some((track, value))
        })
        .collect();
    state.motion_playback.entry(node.id).or_default().scene_time_cycles_running = time_values.iter()
        .any(|(track, _)| state.motion_time_phases.get(&(node.id, track.target, track.property))
            .is_some_and(|phase| phase.running));
    if let Some(animation) = state.motion_set_animations.get_mut(node.id) {
        for track in temporary_time_cycles {
            if let Some(index) = node
                .children
                .iter()
                .position(|child| child.id == track.target)
            {
                let phase = animation
                    .time_phases
                    .entry((track.target, track.property))
                    .or_default();
                time_values.push((track, phase.sample(track, child_progress[index], frame, density, font_scale)));
            }
        }
    }
    for (track, value) in &time_values {
        if let MotionProperty::Custom(name) = track.property {
            state
                .motion_custom_values
                .insert((node.id, track.target, name), *value);
        }
    }
    // AndroidX applies endpoint custom splines after time cycles. Custom
    // attributes with KeyAttribute points use a different spline and are not
    // part of this later endpoint pass.
    if !has_temporary_custom_entries {
        for &track in &custom_tracks {
            if !custom_has_keys(&track)
                && track.start.is_some_and(MotionCustomValue::is_continuous)
                && track.end.is_some_and(MotionCustomValue::is_continuous)
                && time_values.iter().any(|(cycle, _)| cycle.target == track.target
                    && matches!(cycle.property, MotionProperty::Custom(name) if name == track.name))
                && let Some(index) = node.children.iter().position(|child| child.id == track.target)
                && let Some(value) = sample_custom(&track, child_progress[index], density, font_scale)
            {
                state.motion_custom_values.insert((node.id, track.target, track.name), value);
            }
        }
    }
    for &(target, name, start, end) in &temporary_custom_values {
        if start.is_some_and(MotionCustomValue::is_continuous)
            && end.is_some_and(MotionCustomValue::is_continuous)
            && !temporary_keyed_custom.contains(&(target, name))
            && let Some(value) = (MotionCustomTrack { target, name, start, end, linear: false, keys: &[] }).sample(t, density, font_scale)
        {
            state.motion_custom_values.insert((node.id, target, name), value);
        }
    }
    let selected_cycle_keys = state.motion_cycle_selected_keys.clone();
    let cycle_selection = |track: &MotionCycleTrack| {
        scene.cycles.iter().any(|candidate| std::ptr::eq(candidate, track))
            .then(|| selected_cycle_keys.get(&(node.id, track.target, track.property))).flatten()
    };
    let cycle_active = |track: &MotionCycleTrack| cycle_selection(track).is_none_or(|selected| !selected.keys.is_empty());
    let sample_cycle = |track: &MotionCycleTrack, progress| {
        cycle_selection(track).map_or_else(|| track.sample(progress, density, font_scale), |selected|
            track.sample_with_keys(&selected.keys, Some(&selected.units), selected.wave, track.linear, progress, density, font_scale))
    };
    for track in scene.cycles.iter().chain(&temporary_cycles).filter(|track| cycle_active(track)) {
        if let MotionProperty::Custom(name) = track.property
            && let Some(index) = node
                .children
                .iter()
                .position(|child| child.id == track.target)
        {
            state.motion_custom_values.insert(
                (node.id, track.target, name),
                MotionCustomValue::Float(sample_cycle(track, child_progress[index])),
            );
        }
    }
    // AndroidX captures ordinary View properties when starting from an
    // in-flight pose, but its captured MotionPaths contain no custom endpoint
    // attributes. Keep the existing view value until the destination applies
    // its attributes, unless a custom key or oscillator drives that property.
    if let Some(dynamic) = state.motion_dynamic_starts.get(node.id) {
        for (&(target, name), &value) in &dynamic.custom {
            let track = custom_tracks.iter().find(|track| track.target == target && track.name == name);
            let animated = track.is_some_and(&custom_has_keys)
                || scene.cycles.iter().filter(|track| cycle_active(track)).chain(scene.time_cycles.iter().filter(|track|
                    selected_time_cycle_keys.get(&(node.id, track.target, track.property)).is_none_or(|selected| !selected.keys.is_empty()))).any(|track| track.target == target
                    && matches!(track.property, MotionProperty::Custom(key) if key == name));
            if !animated && (progress < 1.0 || track.is_none_or(|track| track.end.is_none())) {
                state.motion_custom_values.insert((node.id, target, name), value);
            }
        }
    }
    let sample_visual = |index: usize,
                         positions: &[Rect],
                         t: f32,
                         state: &LayoutState,
                         independent: &[(&str, MotionViewTransition, f32)],
                         independent_time_values: &[(&str, MotionProperty, MotionCustomValue)],
                         independent_tangents: &[(&str, f32)],
                         terminal_custom: Option<&HashMap<&str, MotionCustomValue>>| {
        let a = &start_children[index];
        let b = &end_children[index];
        let bounds = &positions[index];
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        let tracks = scene
            .property_tracks
            .iter()
            .chain(&temporary_keys)
            .filter(|track| {
                track.target == a.id && (!scene.property_tracks.iter().any(|candidate| std::ptr::eq(candidate, *track))
                    || state.motion_property_selected_keys.get(&(node.id, track.target, track.property)).is_none_or(|selected| selected.active))
            });
        let cycles = scene
            .cycles
            .iter()
            .chain(&temporary_cycles)
            .filter(|track| track.target == a.id && cycle_active(track));
        let timed = time_values.iter().filter(|(track, _)| track.target == a.id);
        let overlay = independent.iter().find(|(target, _, _)| *target == a.id);
        let captured_independent = overlay.and_then(|_| motion_independent_overlay(state, node.id, a.id))
            .and_then(|animation| animation.captured_view);
        let sample_view_track = |transition, source_target, track: &MotionPropertyTrack, start, end, progress| {
            if let Some(units) = state.motion_view_key_units.get(&(node.id, transition, source_target, track.property)) {
                let keys: Vec<_> = track.keys.iter().zip(units.iter()).map(|(&(time, value), unit)| {
                    let value = match unit {
                        MotionDimensionUnit::Dp => value,
                        MotionDimensionUnit::Px => value / state.effective_density(),
                        MotionDimensionUnit::Sp => value * state.effective_font_scale(),
                    };
                    (time, value)
                }).collect();
                track.sample_with_keys(&keys, track.linear, start, end, progress)
            } else {
                track.sample(start, end, progress)
            }
        };
        let sample_property_track = |track: &MotionPropertyTrack, start, end, progress| {
            let selected = scene.property_tracks.iter().any(|candidate| std::ptr::eq(candidate, track))
                .then(|| state.motion_property_selected_keys.get(&(node.id, track.target, track.property))).flatten();
            selected.map_or_else(|| {
                let source = temporary_keys.iter().position(|key| std::ptr::eq(key, track))
                    .and_then(|index| temporary_key_sources.get(index));
                source.map_or_else(|| track.sample(start, end, progress), |&(transition, target)|
                    sample_view_track(transition, target, track, start, end, progress))
            },
                |selected| {
                    let keys: Vec<_> = selected.keys.iter().zip(&selected.units).map(|(&(time, value), unit)| {
                        let value = match unit {
                            MotionDimensionUnit::Dp => value,
                            MotionDimensionUnit::Px => value / state.effective_density(),
                            MotionDimensionUnit::Sp => value * state.effective_font_scale(),
                        };
                        (time, value)
                    }).collect();
                    track.sample_with_keys(&keys, selected.linear, start, end, progress)
                })
        };
        let custom_view_property_names = |property| -> &'static [&'static str] {
            match property {
                MotionProperty::Alpha => &["alpha", "Alpha", "setAlpha"],
                MotionProperty::Rotation => &["rotation", "Rotation", "setRotation"],
                MotionProperty::RotationX => &["rotationX", "RotationX", "setRotationX"],
                MotionProperty::RotationY => &["rotationY", "RotationY", "setRotationY"],
                MotionProperty::ScaleX => &["scaleX", "ScaleX", "setScaleX"],
                MotionProperty::ScaleY => &["scaleY", "ScaleY", "setScaleY"],
                MotionProperty::TranslationX => &["translationX", "TranslationX", "setTranslationX"],
                MotionProperty::TranslationY => &["translationY", "TranslationY", "setTranslationY"],
                MotionProperty::TranslationZ => &["translationZ", "TranslationZ", "setTranslationZ"],
                MotionProperty::Elevation => &["elevation", "Elevation", "setElevation"],
                MotionProperty::PivotX => &["pivotX", "PivotX", "setPivotX"],
                MotionProperty::PivotY => &["pivotY", "PivotY", "setPivotY"],
                _ => &[],
            }
        };
        let custom_view_property_named = |property, name| {
            let spatial = matches!(property, MotionProperty::TranslationX | MotionProperty::TranslationY
                | MotionProperty::TranslationZ | MotionProperty::Elevation | MotionProperty::PivotX | MotionProperty::PivotY);
            match terminal_custom.and_then(|values| values.get(name)).or_else(|| state.motion_custom_values.get(&(node.id, a.id, name))) {
                Some(MotionCustomValue::Float(value)) => Some(if spatial {
                    *value / state.effective_density()
                } else { *value }),
                Some(MotionCustomValue::DimensionDp(value)) => Some(if spatial { *value } else { state.dp(*value) }),
                Some(MotionCustomValue::DimensionPx(value)) => Some(if spatial { *value / state.effective_density() } else { *value }),
                Some(MotionCustomValue::DimensionSp(value)) => Some(if spatial { *value * state.effective_font_scale() } else { state.sp(*value) }),
                Some(MotionCustomValue::PixelDimensionDp(value)) => Some(if spatial { state.dp(*value) } else { state.dp(state.dp(*value)) }),
                Some(MotionCustomValue::PixelDimensionSp(value)) => Some(if spatial { state.sp(*value) } else { state.dp(state.sp(*value)) }),
                _ => None,
            }
        };
        let custom_view_property = |property| custom_view_property_names(property).iter()
            .find_map(|name| custom_view_property_named(property, *name));
        let overlay_affects = |property| {
            let names = custom_view_property_names(property);
            let matches_property = |candidate| candidate == property
                || matches!(candidate, MotionProperty::Custom(name) if names.contains(&name));
            overlay.is_some_and(|(_, entry, _)| {
                entry.keys.iter().any(|track| (track.target.is_empty() || track.target == a.id) && matches_property(track.property))
                    || entry.cycles.iter().chain(entry.time_cycles).any(|track| (track.target.is_empty() || track.target == a.id) && matches_property(track.property))
                    || entry.custom_tracks.iter().any(|track| (track.target.is_empty() || track.target == a.id)
                        && names.contains(&track.name) && !track.keys.is_empty())
            })
        };
        // Endpoint custom splines run after property and time-cycle splines,
        // target pivots and path rotation, but before progress cycles.
        let endpoint_custom_override = |property| {
            let names = custom_view_property_names(property);
            let endpoint_custom = custom_tracks.iter().find(|track| {
                track.target == a.id && names.contains(&track.name) && !custom_has_keys(track)
                    && track.start.is_some() && track.end.is_some()
            });
            let temporary_endpoint_custom = temporary_custom_values.iter().find(|(target, name, start, end)| {
                *target == a.id && names.contains(name)
                    && start.is_some_and(MotionCustomValue::is_continuous)
                    && end.is_some_and(MotionCustomValue::is_continuous)
                    && !temporary_keyed_custom.contains(&(*target, *name))
            });
            let competing_custom_cycle = scene.cycles.iter().filter(|track| cycle_active(track)).any(|track| {
                track.target == a.id && matches!(track.property, MotionProperty::Custom(name) if names.contains(&name))
            });
            if !competing_custom_cycle && !overlay_affects(property)
                && !cycles.clone().any(|track| track.property == property)
            {
                let name = temporary_endpoint_custom.map(|(_, name, _, _)| *name)
                    .or_else(|| (!has_temporary_custom_entries).then_some(endpoint_custom).flatten().map(|track| track.name));
                name.and_then(|name| custom_view_property_named(property, name))
            } else {
                None
            }
        };
        let scene_sample = |property, start, end| {
            if let Some(cycle) = cycles.clone().find(|track| track.property == property) {
                return sample_cycle(cycle, t);
            }
            if let Some((_, value)) =
                timed.clone().find(|(track, _)| track.property == property)
            {
                return value.channels()[0];
            }
            tracks
                .clone()
                .find(|track| track.property == property)
                .map_or_else(|| lerp(start, end), |track| sample_property_track(track, start, end, t))
        };
        let sample = |property, start, end| {
            let start = native_start.get(&(a.id, property)).map(|value| value.as_dp(state)).unwrap_or(start);
            let end = native_end.get(&(a.id, property)).map(|value| value.as_dp(state)).unwrap_or(end);
            let start = state.motion_dynamic_starts.get(node.id).and_then(|dynamic| dynamic.poses.get(a.id)).map_or(start, |pose| {
                let transform = pose.visual.transform.map(|(spec, _)| spec);
                match property {
                    MotionProperty::Alpha => pose.visual.alpha,
                    MotionProperty::Rotation => transform.map_or(0.0, |spec| spec.rot_deg),
                    MotionProperty::RotationX => transform.map_or(0.0, |spec| spec.rot_x_deg),
                    MotionProperty::RotationY => transform.map_or(0.0, |spec| spec.rot_y_deg),
                    MotionProperty::ScaleX => transform.map_or(1.0, |spec| spec.sx),
                    MotionProperty::ScaleY => transform.map_or(1.0, |spec| spec.sy),
                    MotionProperty::TranslationX => transform.map_or(0.0, |spec| spec.tx_dp) * pose.density / density,
                    MotionProperty::TranslationY => transform.map_or(0.0, |spec| spec.ty_dp) * pose.density / density,
                    MotionProperty::Elevation => pose.visual.base_elevation * pose.density / density,
                    MotionProperty::TranslationZ => pose.visual.translation_z * pose.density / density,
                    // Capturing a View does not populate the start point's
                    // transitionPathRotate; AndroidX supplies zero to its spline.
                    MotionProperty::PathRotate => 0.0,
                    _ => start,
                }
            });
            let base = scene_sample(property, start, end);
            let base = captured_independent.map_or(base, |pose| {
                let transform = pose.visual.transform.map(|(spec, _)| spec);
                match property {
                    MotionProperty::Alpha => pose.visual.alpha,
                    MotionProperty::Rotation => transform.map_or(0.0, |spec| spec.rot_deg),
                    MotionProperty::RotationX => transform.map_or(0.0, |spec| spec.rot_x_deg),
                    MotionProperty::RotationY => transform.map_or(0.0, |spec| spec.rot_y_deg),
                    MotionProperty::ScaleX => transform.map_or(1.0, |spec| spec.sx),
                    MotionProperty::ScaleY => transform.map_or(1.0, |spec| spec.sy),
                    MotionProperty::TranslationX | MotionProperty::TranslationY => {
                        let axis = usize::from(property == MotionProperty::TranslationY);
                        let authored = transform.map_or(0.0, |spec| if axis == 0 { spec.tx_dp } else { spec.ty_dp });
                        let previous_runtime = pose.translation_px[axis] / pose.density - authored;
                        let current_runtime = state.view_translation.get(a.id).copied().unwrap_or([0.0; 2])[axis];
                        if (current_runtime - previous_runtime).abs() > 0.0001 { base }
                        else { authored * pose.density / density }
                    },
                    MotionProperty::Elevation => pose.visual.base_elevation * pose.density / density,
                    MotionProperty::TranslationZ => pose.visual.translation_z * pose.density / density,
                    _ => base,
                }
            });
            if let Some((_, entry, progress)) = overlay
                && let Some(track) = entry.cycles.iter().find(|track| {
                    track.property == property
                        && (track.target.is_empty() || track.target == a.id)
                })
            {
                return track.sample(*progress, density, font_scale);
            }
            let names = custom_view_property_names(property);
            if let Some((_, entry, _)) = overlay
                && let Some(name) = entry.cycles.iter().find_map(|track| match track.property {
                    MotionProperty::Custom(name) if (track.target.is_empty() || track.target == a.id)
                        && names.contains(&name) => Some(name),
                    _ => None,
                })
                && let Some(value) = custom_view_property_named(property, name)
            {
                return value;
            }
            if let Some((_, _, value)) = independent_time_values
                .iter()
                .find(|(target, candidate, _)| *target == a.id && *candidate == property)
            {
                return value.channels()[0];
            }
            if let Some(name) = independent_time_values.iter().find_map(|(target, candidate, _)| match candidate {
                MotionProperty::Custom(name) if *target == a.id && names.contains(name) => Some(*name),
                _ => None,
            })
                && let Some(value) = custom_view_property_named(property, name)
            {
                return value;
            }
            if let Some((_, entry, progress)) = overlay
                && let Some(track) = entry.keys.iter().find(|track| {
                    track.property == property
                        && (track.target.is_empty() || track.target == a.id)
                })
            {
                return sample_view_track(entry.id, track.target, track, base, base, *progress);
            }
            if let Some((_, entry, _)) = overlay
                && let Some(track) = entry.custom_tracks.iter().find(|track| (track.target.is_empty() || track.target == a.id)
                    && names.contains(&track.name) && !track.keys.is_empty())
                && let Some(value) = custom_view_property_named(property, track.name)
            {
                return value;
            }
            let custom_progress_cycle = scene.cycles.iter().chain(&temporary_cycles).filter(|track| cycle_active(track)).find_map(|track| match track.property {
                MotionProperty::Custom(name) if track.target == a.id && names.contains(&name) => Some(name),
                _ => None,
            });
            let native_progress_cycle = cycles.clone().any(|track| track.property == property);
            if let Some(name) = custom_progress_cycle
                && !native_progress_cycle && !overlay_affects(property)
                && let Some(value) = custom_view_property_named(property, name)
            {
                return value;
            }
            if let Some(value) = endpoint_custom_override(property) {
                return value;
            }
            let custom_time_cycle = time_values.iter().find_map(|(track, _)| match track.property {
                MotionProperty::Custom(name) if track.target == a.id && names.contains(&name) => Some(name),
                _ => None,
            });
            if let Some(name) = custom_time_cycle
                && !native_progress_cycle && !overlay_affects(property)
                && !timed.clone().any(|(track, _)| track.property == property)
                && let Some(value) = custom_view_property_named(property, name)
            {
                return value;
            }
            if !tracks.clone().any(|track| track.property == property)
                && !cycles.clone().any(|track| track.property == property)
                && !timed.clone().any(|(track, _)| track.property == property)
            {
                custom_view_property(property).unwrap_or(base)
            } else {
                base
            }
        };
        let is_dynamic = state.motion_dynamic_starts.contains_key(node.id);
        let inserted_edge = state.motion_transitions.get(node.id).is_some_and(|(edges, active)| {
            let edge = edges[*active];
            state.motion_inserted_set_bases.contains_key(&(node.id, edge.start_state))
                || state.motion_inserted_set_bases.contains_key(&(node.id, edge.end_state))
        });
        let destination_path_metadata_known = is_dynamic && state.motion_transitions.get(node.id).is_some_and(|(edges, active)| {
            let destination = edges[*active].end_state;
            let concrete = state.motion_selected_tag_set(node.id, destination);
            state.motion_set_path_rotations.contains_key(&(node.id, concrete))
                || state.motion_runtime_set_native.contains_key(&(node.id, destination))
        });
        let offsets = scene
            .path_rotations
            .iter()
            .find(|(target, _, _)| *target == a.id)
            .filter(|_| !inserted_edge && (!destination_path_metadata_known || native_end.contains_key(&(a.id, MotionProperty::PathRotate))));
        let path_rotation = (offsets.is_some()
            || (!is_dynamic && native_start.contains_key(&(a.id, MotionProperty::PathRotate)))
            || native_end.contains_key(&(a.id, MotionProperty::PathRotate))
            || overlay.is_some_and(|(_, entry, _)| entry.keys.iter().any(|track| track.property == MotionProperty::PathRotate && (track.target.is_empty() || track.target == a.id))
                || entry.cycles.iter().chain(entry.time_cycles).any(|track| track.property == MotionProperty::PathRotate && (track.target.is_empty() || track.target == a.id)))
            || timed
                .clone()
                .any(|(track, _)| track.property == MotionProperty::PathRotate)
            || cycles
                .clone()
                .any(|track| track.property == MotionProperty::PathRotate)
            || tracks
                .clone()
                .any(|track| track.property == MotionProperty::PathRotate))
        .then(|| {
            let (_, start, end) = offsets.copied().unwrap_or(("", 0.0, 0.0));
            let [t0, t1] = motion_sample_span(t, 0.0001);
            let before = position(index, t0);
            let after = position(index, t1);
            let tangent = if overlay.is_some_and(|(_, entry, _)| entry.keys.iter().any(|track| track.property == MotionProperty::PathRotate && (track.target.is_empty() || track.target == a.id))
                || entry.cycles.iter().chain(entry.time_cycles).any(|track| track.property == MotionProperty::PathRotate && (track.target.is_empty() || track.target == a.id))) {
                independent_tangents.iter().find(|(target, _)| *target == a.id).map_or(0.0, |(_, angle)| *angle)
            } else {
                // MotionPaths applies its own endpoint pathRotate along the center
                // trajectory. ViewSpline and oscillators use the x/y spline
                // derivative; relative motion changes that derivative to center velocity.
                let driven = tracks.clone().any(|track| track.property == MotionProperty::PathRotate)
                    || cycles.clone().any(|track| track.property == MotionProperty::PathRotate)
                    || timed.clone().any(|(track, _)| track.property == MotionProperty::PathRotate);
                let center = !driven || relative_targets.iter().any(|(child, _)| *child == a.id);
                let dx = after.x - before.x + if center { (after.width - before.width) * 0.5 } else { 0.0 };
                let dy = after.y - before.y + if center { (after.height - before.height) * 0.5 } else { 0.0 };
                dy.atan2(dx).to_degrees()
            };
            tangent + sample(MotionProperty::PathRotate, start, end)
        });
        let start_transform = a.view_transform();
        let end_transform = b.view_transform();
        let has_transform = state.motion_dynamic_starts.get(node.id).and_then(|dynamic| dynamic.poses.get(a.id)).is_some_and(|pose| pose.visual.transform.is_some())
            || captured_independent.is_some_and(|pose| pose.visual.transform.is_some())
            || path_rotation.is_some()
            || [MotionProperty::Rotation, MotionProperty::RotationX, MotionProperty::RotationY, MotionProperty::ScaleX, MotionProperty::ScaleY,
                MotionProperty::TranslationX, MotionProperty::TranslationY, MotionProperty::PivotX, MotionProperty::PivotY]
                .into_iter().any(|property| native_start.contains_key(&(a.id, property)) || native_end.contains_key(&(a.id, property)))
            || [MotionProperty::Rotation, MotionProperty::RotationX, MotionProperty::RotationY, MotionProperty::ScaleX, MotionProperty::ScaleY,
                MotionProperty::TranslationX, MotionProperty::TranslationY, MotionProperty::PivotX, MotionProperty::PivotY]
                .into_iter().any(|property| custom_view_property(property).is_some())
            || overlay.is_some_and(|(_, entry, _)| {
                entry.keys.iter().any(|key| {
                    (key.target.is_empty() || key.target == a.id) && !matches!(
                        key.property,
                        MotionProperty::Alpha | MotionProperty::Elevation | MotionProperty::TranslationZ | MotionProperty::Progress | MotionProperty::Custom(_)
                    )
                }) || entry.cycles.iter().any(|key| {
                    (key.target.is_empty() || key.target == a.id) && !matches!(
                        key.property,
                        MotionProperty::Alpha | MotionProperty::Elevation | MotionProperty::TranslationZ | MotionProperty::Progress | MotionProperty::Custom(_)
                    )
                }) || entry.time_cycles.iter().any(|key| {
                    (key.target.is_empty() || key.target == a.id) && !matches!(
                        key.property,
                        MotionProperty::Alpha | MotionProperty::Elevation | MotionProperty::TranslationZ | MotionProperty::Progress | MotionProperty::Custom(_)
                    )
                })
            })
            || timed.clone().any(|(track, _)| {
                !matches!(
                    track.property,
                    MotionProperty::Alpha | MotionProperty::Elevation | MotionProperty::TranslationZ | MotionProperty::Progress | MotionProperty::Custom(_)
                )
            })
            || cycles.clone().any(|track| {
                !matches!(
                    track.property,
                    MotionProperty::Alpha | MotionProperty::Elevation | MotionProperty::TranslationZ | MotionProperty::Progress | MotionProperty::Custom(_)
                )
            })
            || start_transform.is_some()
            || end_transform.is_some()
            || tracks.clone().any(|track| {
                !matches!(
                    track.property,
                    MotionProperty::Alpha | MotionProperty::Elevation | MotionProperty::TranslationZ | MotionProperty::Progress | MotionProperty::Custom(_)
                )
            });
        let target = match &dynamic_pivots {
            Some(pivots) => pivots.get(a.id).copied(),
            None => scene.pivot_targets.iter().find(|(child, _)| *child == a.id).map(|(_, target)| *target),
        };
        let target_pivot = target
            .and_then(|target| node.children.iter().position(|child| child.id == target))
            .filter(|_| bounds.width > 0.0 && bounds.height > 0.0)
            .map(|index| {
                let target = positions[index];
                [
                    target.x + target.width * 0.5 - bounds.x,
                    target.y + target.height * 0.5 - bounds.y,
                ]
            });
        let transform = (has_transform || target_pivot.is_some()).then(|| {
            let identity = ViewTransformSpec {
                tx_dp: 0.0,
                ty_dp: 0.0,
                sx: 1.0,
                sy: 1.0,
                rot_deg: 0.0, rot_x_deg: 0.0, rot_y_deg: 0.0,
                px: TransformPivot::Center,
                py: TransformPivot::Center,
            };
            let a = start_transform.unwrap_or(identity);
            let b = end_transform.unwrap_or(identity);
            let pivot = |property, start: TransformPivot, end: TransformPivot, extent, target: Option<f32>| {
                let captured = state.motion_dynamic_starts.get(node.id).and_then(|dynamic| dynamic.poses.get(node.children[index].id)).map(|pose| {
                    let axis = usize::from(property == MotionProperty::PivotY);
                    pose.visual.transform.map_or(if axis == 0 { pose.rect.width * 0.5 } else { pose.rect.height * 0.5 }, |(_, pivot)| pivot[axis])
                });
                let native_from = captured.map(|value| value / state.effective_density())
                    .or_else(|| native_start.get(&(node.children[index].id, property)).map(|value| value.as_dp(state)));
                let native_to = native_end.get(&(node.children[index].id, property)).map(|value| value.as_dp(state));
                let in_dp = |pivot: TransformPivot| match pivot {
                    TransformPivot::Center => 0.0,
                    _ => pivot.resolve(extent, state) / state.effective_density(),
                };
                let names = custom_view_property_names(property);
                let custom_progress_cycle = cycles.clone().find_map(|track| match track.property {
                    MotionProperty::Custom(name) if names.contains(&name) => Some(name),
                    _ => None,
                });
                let custom_time_cycle = timed.clone().find_map(|(track, _)| match track.property {
                    MotionProperty::Custom(name) if names.contains(&name) => Some(name),
                    _ => None,
                });
                let base = if let Some(track) = cycles.clone().find(|track| track.property == property) {
                    state.dp(sample_cycle(track, t))
                } else if let Some(value) = custom_progress_cycle.and_then(|name| custom_view_property_named(property, name)) {
                    state.dp(value)
                } else if let Some(value) = endpoint_custom_override(property) {
                    state.dp(value)
                } else if let Some(target) = target {
                    target
                } else if let Some((_, value)) = timed.clone().find(|(track, _)| track.property == property) {
                    state.dp(value.channels()[0])
                } else if let Some(value) = custom_time_cycle.and_then(|name| custom_view_property_named(property, name)) {
                    state.dp(value)
                } else if let Some(track) = tracks.clone().find(|track| track.property == property) {
                    // AndroidX supplies zero for a missing pivot on a keyed axis.
                    state.dp(sample_property_track(track, native_from.unwrap_or_else(|| in_dp(start)), native_to.unwrap_or_else(|| in_dp(end)), t))
                } else if let Some(value) = custom_view_property(property) {
                    state.dp(value)
                } else if captured.is_some() && native_to.is_none() {
                    lerp(captured.unwrap(), end.resolve(extent, state))
                } else if native_from.is_some() || native_to.is_some() {
                    state.dp(lerp(native_from.unwrap_or_else(|| in_dp(start)), native_to.unwrap_or_else(|| in_dp(end))))
                } else {
                    lerp(start.resolve(extent, state), end.resolve(extent, state))
                };
                let base = captured_independent.map_or(base, |pose| {
                    let axis = usize::from(property == MotionProperty::PivotY);
                    pose.visual.transform.map_or(if axis == 0 { pose.rect.width * 0.5 } else { pose.rect.height * 0.5 }, |(_, pivot)| pivot[axis])
                });
                if let Some((_, entry, progress)) = overlay
                    && let Some(track) = entry.cycles.iter().find(|track| {
                        track.property == property && (track.target.is_empty() || track.target == node.children[index].id)
                    })
                {
                    state.dp(track.sample(*progress, density, font_scale))
                } else if let Some((_, entry, _)) = overlay
                    && let Some(name) = entry.cycles.iter().find_map(|track| match track.property {
                        MotionProperty::Custom(name) if (track.target.is_empty() || track.target == node.children[index].id)
                            && names.contains(&name) => Some(name),
                        _ => None,
                    })
                    && let Some(value) = custom_view_property_named(property, name)
                {
                    state.dp(value)
                } else if let Some((_, _, value)) = independent_time_values.iter().find(|(target, candidate, _)|
                    *target == node.children[index].id && *candidate == property)
                {
                    state.dp(value.channels()[0])
                } else if let Some(name) = independent_time_values.iter().find_map(|(target, candidate, _)| match candidate {
                    MotionProperty::Custom(name) if *target == node.children[index].id && names.contains(name) => Some(*name),
                    _ => None,
                })
                    && let Some(value) = custom_view_property_named(property, name)
                {
                    state.dp(value)
                } else if let Some((_, entry, progress)) = overlay
                    && let Some(track) = entry.keys.iter().find(|track| {
                        track.property == property && (track.target.is_empty() || track.target == node.children[index].id)
                    })
                {
                    let in_dp = base / state.effective_density();
                    state.dp(sample_view_track(entry.id, track.target, track, in_dp, in_dp, *progress))
                } else if let Some((_, entry, _)) = overlay
                    && let Some(track) = entry.custom_tracks.iter().find(|track| {
                        (track.target.is_empty() || track.target == node.children[index].id)
                            && names.contains(&track.name) && !track.keys.is_empty()
                    })
                    && let Some(value) = custom_view_property_named(property, track.name)
                {
                    state.dp(value)
                } else {
                    base
                }
            };
            (
                ViewTransformSpec {
                    tx_dp: sample(MotionProperty::TranslationX, a.tx_dp, b.tx_dp),
                    ty_dp: sample(MotionProperty::TranslationY, a.ty_dp, b.ty_dp),
                    rot_x_deg: sample(MotionProperty::RotationX, a.rot_x_deg, b.rot_x_deg),
                    rot_y_deg: sample(MotionProperty::RotationY, a.rot_y_deg, b.rot_y_deg),
                    sx: sample(MotionProperty::ScaleX, a.sx, b.sx),
                    sy: sample(MotionProperty::ScaleY, a.sy, b.sy),
                    rot_deg: if path_rotation.is_some()
                        && !overlay_affects(MotionProperty::PathRotate)
                        && !cycles.clone().any(|track| track.property == MotionProperty::PathRotate)
                        && let Some(rotation) = endpoint_custom_override(MotionProperty::Rotation)
                    {
                        rotation
                    } else if let Some(rotation) = path_rotation {
                        if overlay_affects(MotionProperty::Rotation)
                            && let Some((_, entry, progress)) = overlay
                            && let Some(track) = entry
                                .keys
                                .iter()
                                .find(|track| track.property == MotionProperty::Rotation
                                    && (track.target.is_empty() || track.target == node.children[index].id))
                            && !entry.cycles.iter().chain(entry.time_cycles).any(|track| {
                                (track.target.is_empty() || track.target == node.children[index].id)
                                    && matches!(track.property, MotionProperty::Rotation | MotionProperty::Custom("rotation" | "Rotation"))
                            })
                        {
                            sample_view_track(entry.id, track.target, track, rotation, rotation, *progress)
                        } else if overlay_affects(MotionProperty::Rotation) {
                            sample(MotionProperty::Rotation, rotation, rotation)
                        } else if !overlay_affects(MotionProperty::PathRotate)
                            && !cycles.clone().any(|track| track.property == MotionProperty::PathRotate)
                            && cycles.clone().any(|track| matches!(track.property, MotionProperty::Rotation | MotionProperty::Custom("rotation" | "Rotation")))
                        {
                            sample(MotionProperty::Rotation, rotation, rotation)
                        } else {
                            rotation
                        }
                    } else {
                        sample(MotionProperty::Rotation, a.rot_deg, b.rot_deg)
                    },
                    ..identity
                },
                [
                    pivot(MotionProperty::PivotX, a.px, b.px, bounds.width, target_pivot.map(|p| p[0])),
                    pivot(MotionProperty::PivotY, a.py, b.py, bounds.height, target_pivot.map(|p| p[1])),
                ],
            )
        });
        let (_, mut ignore_start, mut ignore_end) = scene
            .visibility_modes
            .iter()
            .copied()
            .find(|(target, _, _)| *target == a.id)
            .unwrap_or(("", false, false));
        if let Some((edges, active)) = state.motion_transitions.get(node.id)
            && state.motion_set_animations.get(node.id).is_none()
            && (inserted_edge || state.motion_runtime_set_visibility_modes.contains_key(&(node.id, edges[*active].start_state))
                || state.motion_runtime_set_visibility_modes.contains_key(&(node.id, edges[*active].end_state)))
        {
            let edge = edges[*active];
            ignore_start = state.motion_set_visibility_ignored(node.id, edge.start_state, a.id);
            ignore_end = state.motion_set_visibility_ignored(node.id, edge.end_state, a.id);
        }
        let captured = state.motion_dynamic_starts.get(node.id).and_then(|dynamic| dynamic.poses.get(a.id));
        if captured.is_some() { ignore_start = false; }
        let start_visibility = captured.map_or_else(|| a.effective_visibility(state), |pose| pose.visual.visibility);
        let end_visibility = b.effective_visibility(state);
        let visibility = if ignore_start || t <= 0.0 || start_visibility == end_visibility {
            start_visibility
        } else if t >= 1.0 {
            end_visibility
        } else {
            Visibility::Visible
        };
        let alpha = |node: &Node, visibility, ignore| {
            if ignore || visibility == Visibility::Visible {
                node.view_alpha
            } else {
                0.0
            }
        };
        let start_alpha = alpha(a, start_visibility, ignore_start);
        let end_alpha = alpha(b, end_visibility, ignore_end);
        let alpha = sample(MotionProperty::Alpha, start_alpha, end_alpha);
        let start_elevation = a.xml_elevation();
        let end_elevation = b.xml_elevation();
        let elevation = sample(
            MotionProperty::Elevation,
            a.motion_base_elevation(state),
            b.motion_base_elevation(state),
        );
        let has_elevation_track = tracks.clone().any(|track| track.property == MotionProperty::Elevation)
            || native_start.contains_key(&(a.id, MotionProperty::Elevation))
            || native_end.contains_key(&(a.id, MotionProperty::Elevation))
            || custom_view_property(MotionProperty::Elevation).is_some()
            || cycles.clone().any(|track| track.property == MotionProperty::Elevation)
            || timed.clone().any(|(track, _)| track.property == MotionProperty::Elevation)
            || overlay.is_some_and(|(_, entry, _)| {
                entry.keys.iter().any(|track| {
                    track.property == MotionProperty::Elevation
                        && (track.target.is_empty() || track.target == a.id)
                }) || entry.cycles.iter().chain(entry.time_cycles).any(|track| {
                    track.property == MotionProperty::Elevation
                        && (track.target.is_empty() || track.target == a.id)
                })
            });
        let start_z = a.xml_translation_z();
        let end_z = b.xml_translation_z();
        let z = sample(MotionProperty::TranslationZ, start_z.unwrap_or_default(), end_z.unwrap_or_default());
        let has_z_track = tracks.clone().any(|track| track.property == MotionProperty::TranslationZ)
            || native_start.contains_key(&(a.id, MotionProperty::TranslationZ))
            || native_end.contains_key(&(a.id, MotionProperty::TranslationZ))
            || custom_view_property(MotionProperty::TranslationZ).is_some()
            || cycles.clone().any(|track| track.property == MotionProperty::TranslationZ)
            || timed.clone().any(|(track, _)| track.property == MotionProperty::TranslationZ)
            || overlay.is_some_and(|(_, entry, _)| {
                entry.keys.iter().any(|track| track.property == MotionProperty::TranslationZ && (track.target.is_empty() || track.target == a.id))
                    || entry.cycles.iter().chain(entry.time_cycles).any(|track| track.property == MotionProperty::TranslationZ && (track.target.is_empty() || track.target == a.id))
            });
        let depth = elevation + z;
        let elevation_component = elevation;
        let elevation = (state.motion_dynamic_starts.get(node.id).and_then(|dynamic| dynamic.poses.get(a.id)).is_some_and(|pose| pose.visual.elevation.is_some())
            || has_elevation_track || (has_z_track && z != 0.0)
            || start_elevation.is_some() || end_elevation.is_some()
            || ((start_z.is_some() || end_z.is_some()) && z != 0.0))
            .then_some(depth.max(0.0));
        let has_progress_track = tracks.clone().any(|track| track.property == MotionProperty::Progress)
            || native_start.contains_key(&(a.id, MotionProperty::Progress))
            || native_end.contains_key(&(a.id, MotionProperty::Progress))
            || cycles.clone().any(|track| track.property == MotionProperty::Progress)
            || timed.clone().any(|(track, _)| track.property == MotionProperty::Progress)
            || overlay.is_some_and(|(_, entry, _)| entry.keys.iter().any(|track| {
                track.property == MotionProperty::Progress && (track.target.is_empty() || track.target == a.id)
            }) || entry.cycles.iter().chain(entry.time_cycles).any(|track| {
                track.property == MotionProperty::Progress && (track.target.is_empty() || track.target == a.id)
            }));
        MotionChildVisual {
            node_id: a.id,
            visibility,
            alpha,
            elevation,
            depth,
            base_elevation: elevation_component,
            translation_z: z,
            background_color: ["backgroundColor", "BackgroundColor", "setBackgroundColor"].into_iter().find_map(|name| {
                match state.motion_custom_values.get(&(node.id, a.id, name)) {
                    Some(MotionCustomValue::Color([r, g, b, alpha])) => Some(crate::Color(*r, *g, *b, *alpha)),
                    _ => None,
                }
            }),
            text_color: ["textColor", "TextColor", "setTextColor"].into_iter().find_map(|name| {
                match state.motion_custom_values.get(&(node.id, a.id, name)) {
                    Some(MotionCustomValue::Color([r, g, b, alpha])) => Some(crate::Color(*r, *g, *b, *alpha)),
                    _ => None,
                }
            }),
            progress: ["progress", "Progress", "setProgress"].into_iter().find_map(|name| {
                match state.motion_custom_values.get(&(node.id, a.id, name)) {
                    Some(MotionCustomValue::Integer(value)) => Some(*value),
                    _ => None,
                }
            }),
            animated_progress: has_progress_track.then(|| sample(MotionProperty::Progress, 0.0, 0.0)),
            clip_child: false,
            transform,
        }
    };
    let existing_independent: std::collections::HashSet<_> = state.motion_independent_views.keys()
        .filter(|(scene, _)| *scene == node.id).copied().collect();
    let view_touch_enabled = state.motion_current_state(node.id).is_some()
        && !state.motion_set_animations.get(node.id).is_some_and(|animation| animation.listener_progress > 0.0);
    if view_touch_enabled && state.motion_interaction_enabled(node.id) == Some(true)
        && !frame.input.cancelled
        && !frame.input.blurred
        && (frame.input.pressed || frame.input.released)
        && let Some(entries) = state.motion_view_transitions.get(node.id).copied()
    {
        for entry in entries {
            let triggered = match entry.touch {
                Some(MotionViewTouch::Down | MotionViewTouch::DownUp) => frame.input.pressed,
                Some(MotionViewTouch::Up) => frame.input.released,
                None => false,
            };
            if !triggered || state.motion_view_transition_enabled(node.id, entry.id) != Some(true) {
                continue;
            }
            let targets: Vec<_> = node
                .children
                .iter()
                .enumerate()
                .filter_map(|(slot, child)| {
                    if !state.motion_view_matches_target(node.id, *entry, child.id) {
                        return None;
                    }
                    let hit = state
                        .motion_layout_derivatives
                        .get(&(node.id, child.id))
                        .filter(|sample| sample.rendered.parent == bounds && sample.rendered.independent)
                        .map_or_else(
                            || {
                                let visual =
                                    sample_visual(slot, &positions, child_progress[slot], state, &[], &[], &[], None);
                                let hit = motion_hit_bounds(transformed_corners(positions[slot], visual, state));
                                hit
                            },
                            |sample| sample.rendered.hit_bounds(state),
                        );
                    let layout = state.motion_layout_derivatives.get(&(node.id, child.id))
                        .filter(|sample| sample.rendered.parent == bounds && sample.rendered.independent)
                        .map_or(positions[slot], |sample| sample.rendered.rect);
                    frame.input.pointer.filter(|&point| frame.clip.contains(point)
                        && motion_direct_hit_contains(hit, layout, bounds, point)).map(|_| child.id)
                })
                .collect();
            if !targets.is_empty() {
                let playback = state.motion_playback.entry(node.id).or_default();
                if playback.drag.is_some_and(|drag| drag.claimed) {
                    continue;
                }
                let pending = playback.drag.take();
                if state.run_motion_view_transition_on(node.id, entry.id, Some(&targets), false) {
                    if entry.independent {
                        for target in &targets {
                            if let Some(index) = node.children.iter().position(|child| child.id == *target) {
                                let rect = state.motion_layout_derivatives.get(&(node.id, *target))
                                    .filter(|sample| sample.rendered.parent == bounds)
                                    .map_or(positions[index], |sample| sample.rendered.rect);
                                if let Some(animation) = state.motion_independent_views.get_mut(&(node.id, *target)) {
                                    animation.position_baseline = Some((rect, bounds));
                                }
                            }
                        }
                    }
                    frame.wake_at(frame.time() + 1.0 / 60.0);
                    if !entry.independent {
                        break;
                    }
                }
                state.motion_playback.entry(node.id).or_default().drag = pending;
            }
        }
    }
    let mut independent_time_values = Vec::new();
    let mut independent_tangents = Vec::new();
    let mut independent = Vec::new();
    let mut completed_views = Vec::new();
    let mut finished_views = Vec::new();
    if state.motion_playback.get(node.id).is_some_and(|playback|
        playback.target.is_some() || playback.drag.is_some() || playback.nested_scroll.is_some() || playback.scene_time_cycles_running)
        || state.motion_set_animations.contains_key(node.id) {
        state.motion_finished_independent.retain(|(owner, _), _| *owner != node.id);
    }
    let mut completed_independent_collisions = Vec::new();
    let has_independent_collision = state.motion_independent_views.iter().any(|(&(owner, _), animation)|
        owner == node.id && animation.triggers.iter().any(|(trigger, _)| trigger.collision.is_some()));
    let mut independent_trigger_events = Vec::new();
    let sample_independent_triggers = |animation: &mut MotionIndependentView, progress: f32, events: &mut Vec<(u64, usize, MotionTriggerEvent)>| {
        for (index, (trigger, tracker)) in animation.triggers.iter_mut().enumerate() {
            // Collision triggers require geometry from the controller's current
            // layout pass and are handled separately from threshold triggers.
            if trigger.collision.is_some() { continue; }
            let progress = motion_view_adjusted_progress(animation.transition, trigger.target, progress);
            let [cross, positive, negative] = tracker.evaluate(*trigger, progress);
            if cross || positive || negative {
                events.push((animation.order, index, MotionTriggerEvent { scene: node.id, trigger: *trigger, progress, cross, positive, negative }));
            }
        }
    };
    let pointer = frame.input.pointer;
    let mut exited = Vec::new();
    if let Some(point) = pointer.filter(|_| view_touch_enabled && !frame.input.pressed) {
        for (index, child) in node.children.iter().enumerate() {
            let key = (node.id, child.id);
            let Some(animation) = state.motion_independent_views.get(&key) else {
                continue;
            };
            if !existing_independent.contains(&key) || animation.last_pointer == pointer
            {
                continue;
            }
            let hit = state.motion_layout_derivatives
                .get(&key)
                .filter(|sample| sample.rendered.parent == bounds)
                .map_or_else(
                    || {
                        let visual = sample_visual(index, &positions, child_progress[index], state, &[], &[], &[], None);
                        motion_hit_bounds(transformed_corners(positions[index], visual, state))
                    },
                    |sample| sample.rendered.hit_bounds(state),
                );
            let layout = state.motion_layout_derivatives.get(&key)
                .filter(|sample| sample.rendered.parent == bounds)
                .map_or(positions[index], |sample| sample.rendered.rect);
            if !motion_direct_hit_contains(hit, layout, bounds, point) {
                exited.push(child.id);
            }
        }
        // AndroidX compares the MotionLayout-local pointer with getHitRect(),
        // which is in the target view's immediate-parent coordinates.
        let local = [(point[0] - bounds.x).trunc(), (point[1] - bounds.y).trunc()];
        for (&(owner, target), animation) in &state.motion_independent_views {
            if owner != node.id || target == node.id || node.children.iter().any(|child| child.id == target)
                || !existing_independent.contains(&(owner, target)) || animation.last_pointer == pointer
            { continue; }
            if state.motion_collision_bounds.get(&(owner, target)).is_some_and(|(_, _, hit)| !hit.contains(local)) {
                exited.push(target);
            }
        }
    }
    state
        .motion_independent_views
        .retain(|(scene, target), animation| {
            if *scene != node.id {
                return true;
            }
            if frame.reduced_motion() {
                let terminal = if animation.reversing { 0.0 } else { 1.0 };
                sample_independent_triggers(animation, animation.transition.easing.sample_interpolator(terminal), &mut independent_trigger_events);
                for &track in animation.transition.time_cycles {
                    if track.property == MotionProperty::Progress || matches!(track.property, MotionProperty::Custom(name) if nested_custom_property(name) == Some(MotionProperty::Progress)) {
                        let value = animation.time_phases.entry(track.property).or_default().sample(track,
                            animation.transition.easing.sample(terminal), frame, density, font_scale);
                        animation.time_values.insert(track.property, value);
                    }
                }
                completed_views.push((animation.transition, terminal, animation.time_values.clone()));
                {
                    animation.progress = terminal;
                    let progress = motion_view_adjusted_progress(animation.transition, *target,
                        animation.transition.easing.sample_interpolator(terminal));
                    for &track in animation.transition.time_cycles {
                        if track.target.is_empty() || track.target == *target {
                            let value = animation.time_phases.entry(track.property).or_default().sample(track, progress, frame, density, font_scale);
                            animation.time_values.insert(track.property, value);
                        }
                    }
                    finished_views.push((*target, animation.clone()));
                }
                if has_independent_collision {
                    animation.progress = terminal;
                    let progress = motion_view_adjusted_progress(animation.transition, *target,
                        animation.transition.easing.sample_interpolator(terminal));
                    for &track in animation.transition.time_cycles {
                        if (track.target.is_empty() || track.target == *target)
                            && !animation.time_values.contains_key(&track.property) {
                            let value = animation.time_phases.entry(track.property).or_default().sample(track, progress, frame, density, font_scale);
                            animation.time_values.insert(track.property, value);
                        }
                    }
                    completed_independent_collisions.push((*target, animation.clone()));
                }
                return false;
            }
            let now = frame.time();
            let held = matches!(animation.transition.touch, Some(MotionViewTouch::DownUp));
            if existing_independent.contains(&(*scene, *target)) && !animation.reversing
                && ((view_touch_enabled && (frame.input.released || exited.contains(target))) || frame.input.cancelled || frame.input.blurred)
            {
                animation.reversing = true;
                // AndroidX's reverse() resets its frame timestamp at the input
                // event, preserving the last rendered pose on the release frame.
                animation.last_frame = Some(now);
            }
            let elapsed = (now - animation.last_frame.replace(now).unwrap_or(now)).max(0.0);
            let duration = if animation.reversing {
                animation
                    .transition
                    .up_duration
                    .unwrap_or(animation.transition.duration)
            } else {
                animation.transition.duration
            };
            let step = if duration == 0.0 {
                1.0
            } else {
                (elapsed / duration) as f32
            };
            animation.progress = if animation.reversing { (animation.progress - step).max(0.0) }
                else { (animation.progress + step).min(1.0) };
            sample_independent_triggers(animation, animation.transition.easing.sample_interpolator(animation.progress), &mut independent_trigger_events);
            animation.last_pointer = pointer;
            if (!animation.reported_forward && !animation.reversing && animation.progress == 1.0)
                || (animation.reversing && animation.progress == 0.0)
            {
                animation.reported_forward = true;
                for &track in animation.transition.time_cycles {
                    if track.property == MotionProperty::Progress || matches!(track.property, MotionProperty::Custom(name) if nested_custom_property(name) == Some(MotionProperty::Progress)) {
                        let value = animation.time_phases.entry(track.property).or_default().sample(track,
                            animation.transition.easing.sample(animation.progress), frame, density, font_scale);
                        animation.time_values.insert(track.property, value);
                    }
                }
                completed_views.push((animation.transition, animation.progress, animation.time_values.clone()));
            }
            if (animation.reversing && animation.progress == 0.0)
                || (!held && animation.progress == 1.0)
            {
                {
                    let progress = motion_view_adjusted_progress(animation.transition, *target,
                        animation.transition.easing.sample_interpolator(animation.progress));
                    for &track in animation.transition.time_cycles {
                        if track.target.is_empty() || track.target == *target {
                            let value = animation.time_phases.entry(track.property).or_default().sample(track, progress, frame, density, font_scale);
                            animation.time_values.insert(track.property, value);
                        }
                    }
                    finished_views.push((*target, animation.clone()));
                }
                if has_independent_collision {
                    let progress = motion_view_adjusted_progress(animation.transition, *target,
                        animation.transition.easing.sample_interpolator(animation.progress));
                    for &track in animation.transition.time_cycles {
                        if track.target.is_empty() || track.target == *target {
                            let value = animation.time_phases.entry(track.property).or_default().sample(track, progress, frame, density, font_scale);
                            animation.time_values.insert(track.property, value);
                        }
                    }
                    completed_independent_collisions.push((*target, animation.clone()));
                }
                return false;
            }
            let progress = motion_view_adjusted_progress(animation.transition, *target,
                animation.transition.easing.sample_interpolator(animation.progress));
            if let Some(track) = animation
                .transition
                .position_tracks
                .iter()
                .find(|track| track.target.is_empty() || track.target == *target)
                && let Some(index) = node.children.iter().position(|child| child.id == *target)
            {
                let (base, parent) = *animation
                    .position_baseline
                    .get_or_insert((positions[index], bounds));
                let [lo, hi] = motion_sample_span(progress, 0.0001);
                let point = |t| track.sample(base, base, parent, MotionPathArc::Unspecified, false, t);
                let before = point(lo);
                let after = point(hi);
                independent_tangents.push((*target,
                    (after.y - before.y).atan2(after.x - before.x).to_degrees()));
                positions[index] = layout_position(track.sample(
                    base,
                    base,
                    parent,
                    MotionPathArc::Unspecified,
                    false,
                    progress,
                ));
            }
            for &track in animation.transition.time_cycles {
                if track.target.is_empty() || track.target == *target {
                    let phase = animation.time_phases.entry(track.property).or_default();
                    let value = phase.sample(track, progress, frame, density, font_scale);
                    animation.time_values.insert(track.property, value);
                    independent_time_values.push((*target, track.property, value));
                }
            }
            independent.push((*target, animation.transition, progress));
            if animation.reversing || animation.progress < 1.0 {
                frame.wake_at(now + 1.0 / 60.0);
            }
            true
        });
    for (target, animation) in finished_views {
        state.motion_finished_independent.insert((node.id, target), animation);
    }
    for (&(owner, target), animation) in &state.motion_finished_independent {
        if owner != node.id || state.motion_independent_views.contains_key(&(owner, target)) { continue; }
        let progress = motion_view_adjusted_progress(animation.transition, target,
            animation.transition.easing.sample_interpolator(animation.progress));
        if let Some(index) = node.children.iter().position(|child| child.id == target)
            && let Some(track) = animation.transition.position_tracks.iter().find(|track| track.target.is_empty() || track.target == target) {
            let (base, parent) = animation.position_baseline.unwrap_or((positions[index], bounds));
            let [lo, hi] = motion_sample_span(progress, 0.0001);
            let before = track.sample(base, base, parent, MotionPathArc::Unspecified, false, lo);
            let after = track.sample(base, base, parent, MotionPathArc::Unspecified, false, hi);
            independent_tangents.push((target, (after.y - before.y).atan2(after.x - before.x).to_degrees()));
            positions[index] = layout_position(track.sample(base, base, parent, MotionPathArc::Unspecified, false, progress));
        }
        independent_time_values.extend(animation.time_values.iter().map(|(&property, &value)| (target, property, value)));
        independent.push((target, animation.transition, progress));
    }
    for (transition, terminal, time_values) in completed_views {
        // Independent controllers apply their terminal custom setter before
        // removal. Preserve that effect for nested progress widgets.
        if !node.children.iter().any(|child| child.id == transition.target)
            && let Some(target) = motion_descendant(node.children, transition.target)
            && matches!(target.kind, Kind::ProgressBar | Kind::SeekBar)
            && let Some(track) = transition.custom_tracks.iter().find(|track|
                (track.target.is_empty() || track.target == target.id)
                    && matches!(track.name, "progress" | "Progress" | "setProgress"))
        {
            let track = MotionCustomTrack { start: None, end: None, ..*track };
            if let Some(MotionCustomValue::Integer(value)) = track.sample(transition.easing.sample(terminal), density, font_scale) {
                state.progress.insert(target.id.to_owned(), (value as f32).clamp(target.min, target.max));
            }
        }
        if !node.children.iter().any(|child| child.id == transition.target)
            && state.motion_scenes.contains_key(transition.target)
        {
            let t = transition.easing.sample(terminal);
            let matches_target = |target: &str| target.is_empty() || target == transition.target;
            let mut value = transition.keys.iter().find(|track| track.property == MotionProperty::Progress && matches_target(track.target))
                .map(|track| track.sample(0.0, 0.0, t));
            for track in transition.custom_tracks.iter().filter(|track| matches_target(track.target)
                && nested_custom_property(track.name) == Some(MotionProperty::Progress))
            {
                let track = MotionCustomTrack { start: None, end: None, ..*track };
                if let Some(custom) = track.sample(t, density, font_scale)
                    && let Some(number) = nested_custom_value(custom, MotionProperty::Progress, state) { value = Some(number); }
            }
            if let Some(timed) = time_values.get(&MotionProperty::Progress) { value = Some(timed.channels()[0]); }
            for (&property, &timed) in &time_values {
                if matches!(property, MotionProperty::Custom(name) if nested_custom_property(name) == Some(MotionProperty::Progress))
                    && let Some(number) = nested_custom_value(timed, MotionProperty::Progress, state) { value = Some(number); }
            }
            for cycle in transition.cycles.iter().filter(|cycle| matches_target(cycle.target)) {
                if cycle.property == MotionProperty::Progress || matches!(cycle.property, MotionProperty::Custom(name) if nested_custom_property(name) == Some(MotionProperty::Progress)) {
                    value = Some(cycle.sample(t, density, font_scale));
                }
            }
            if let Some(value) = value { state.seek_motion_progress(transition.target, value, true); }
        }
        state.finish_motion_view_transition(node.id, transition);
    }
    for &(_, entry, progress) in &independent {
        state.sample_view_custom_tracks(node.id, entry, progress, None);
    }
    for &(target, property, value) in &independent_time_values {
        if let MotionProperty::Custom(name) = property {
            state
                .motion_custom_values
                .insert((node.id, target, name), value);
        }
    }
    for &(target, entry, progress) in &independent {
        for track in entry.cycles {
            if let MotionProperty::Custom(name) = track.property
                && (track.target.is_empty() || track.target == target)
            {
                let value = MotionCustomValue::Float(track.sample(progress, density, font_scale));
                state
                    .motion_custom_values
                    .insert((node.id, target, name), value);
            }
        }
    }
    // Apply temporary custom setters on the completion frame with their
    // actual constraint-set endpoints, including endpoint/key precedence.
    let independent_controls = |target: &str, name: &str| independent.iter().any(|(independent_target, entry, _)|
        *independent_target == target && motion_view_controls_custom_name(*entry, target, name));
    for &entry in &completed_temporary_entries {
        state.sample_view_custom_tracks_filtered(node.id, entry, 1.0, Some(&completed_temporary_custom_values),
            |name| independent_controls(entry.target, name));
    }
    for &(target, property, value) in &completed_temporary_time_values {
        if let MotionProperty::Custom(name) = property {
            if independent_controls(target, name) { continue; }
            state.motion_custom_values.insert((node.id, target, name), value);
        }
    }
    for &(target, name, start, end) in &completed_temporary_custom_values {
        if independent_controls(target, name) { continue; }
        let keyed = completed_temporary_entries.iter().any(|entry| entry.target == target
            && entry.custom_tracks.iter().any(|track| track.name == name && !track.keys.is_empty()
                && (track.target.is_empty() || track.target == target)));
        if !keyed && start.is_some_and(MotionCustomValue::is_continuous) && end.is_some_and(MotionCustomValue::is_continuous)
            && let Some(value) = (MotionCustomTrack { target, name, start, end, linear: false, keys: &[] }).sample(1.0, density, font_scale) {
            state.motion_custom_values.insert((node.id, target, name), value);
        }
    }
    for entry in &completed_temporary_entries {
        for track in entry.cycles {
            if let MotionProperty::Custom(name) = track.property
                && (track.target.is_empty() || track.target == entry.target)
                && !independent_controls(entry.target, name) {
                state.motion_custom_values.insert((node.id, entry.target, name),
                    MotionCustomValue::Float(track.sample(1.0, density, font_scale)));
            }
        }
    }
    // CustomAttribute invokes View.setCameraDistance(float). Apply its sampled
    // value before rendering or hit-testing MotionLayout descendants.
    let camera_values: Vec<_> = state.motion_custom_values.iter().filter_map(|(&(owner, target, name), &value)| {
        (owner == node.id && matches!(name, "cameraDistance" | "CameraDistance" | "setCameraDistance")
            && motion_descendant(node.children, target).is_some())
            .then(|| nested_custom_value(value, MotionProperty::Progress, state).map(|value| (target, value)))
            .flatten()
    }).collect();
    for (target, value) in camera_values { state.set_view_camera_distance(target, value); }
    let sample_with_overlays = |index, positions: &[Rect], progress| {
        sample_visual(index, positions, progress, state, &independent, &independent_time_values, &independent_tangents, None)
    };
    let mut visuals: Vec<_> = child_progress.iter().enumerate()
        .map(|(index, &t)| sample_with_overlays(index, &positions, t))
        .collect();
    // On the completion frame AndroidX still interpolates the temporary
    // controller at position 1 before dispatching its collision triggers.
    // Retain its terminal property keys for that sample after the temporary
    // state has been committed, so hit geometry sees the final transform.
    for entry in &completed_temporary_entries {
        if let Some(index) = node.children.iter().position(|child| child.id == entry.target) {
            let mut overlays = vec![(entry.target, *entry, 1.0)];
            overlays.extend(independent.iter().copied().filter(|(target, _, _)| *target != entry.target));
            let mut time_values = completed_temporary_time_values.clone();
            time_values.extend(independent_time_values.iter().copied().filter(|(target, _, _)| *target != entry.target));
            let mut terminal = sample_visual(index, &positions, child_progress[index], state, &overlays,
                &time_values, &independent_tangents, None);
            if let Some((_, active, _)) = independent.iter().find(|(target, _, _)| *target == entry.target) {
                let current = visuals[index];
                let controls = |property| motion_view_controls_property(*active, entry.target, property);
                if controls(MotionProperty::Alpha) { terminal.alpha = current.alpha; }
                if controls(MotionProperty::Elevation) { terminal.base_elevation = current.base_elevation; }
                if controls(MotionProperty::TranslationZ) { terminal.translation_z = current.translation_z; }
                terminal.depth = terminal.base_elevation + terminal.translation_z;
                if controls(MotionProperty::Elevation) || controls(MotionProperty::TranslationZ) {
                    terminal.elevation = current.elevation.or(terminal.elevation).map(|_| terminal.depth.max(0.0));
                }
                if controls(MotionProperty::Progress) { terminal.progress = current.progress; terminal.animated_progress = current.animated_progress; }
                let identity = ViewTransformSpec { tx_dp: 0.0, ty_dp: 0.0, sx: 1.0, sy: 1.0,
                    rot_deg: 0.0, rot_x_deg: 0.0, rot_y_deg: 0.0, px: TransformPivot::Center, py: TransformPivot::Center };
                let center = [positions[index].width * 0.5, positions[index].height * 0.5];
                let (mut base, mut pivot) = terminal.transform.unwrap_or((identity, center));
                let (live, live_pivot) = current.transform.unwrap_or((identity, center));
                if controls(MotionProperty::TranslationX) { base.tx_dp = live.tx_dp; }
                if controls(MotionProperty::TranslationY) { base.ty_dp = live.ty_dp; }
                if controls(MotionProperty::ScaleX) { base.sx = live.sx; }
                if controls(MotionProperty::ScaleY) { base.sy = live.sy; }
                if controls(MotionProperty::Rotation) || controls(MotionProperty::PathRotate) { base.rot_deg = live.rot_deg; }
                if controls(MotionProperty::RotationX) { base.rot_x_deg = live.rot_x_deg; }
                if controls(MotionProperty::RotationY) { base.rot_y_deg = live.rot_y_deg; }
                if controls(MotionProperty::PivotX) { pivot[0] = live_pivot[0]; }
                if controls(MotionProperty::PivotY) { pivot[1] = live_pivot[1]; }
                if terminal.transform.is_some() || current.transform.is_some() { terminal.transform = Some((base, pivot)); }
            }
            visuals[index] = terminal;
        }
    }
    let before_positions = sample_positions(&before);
    let after_positions = sample_positions(&after);
    let delta = hi - lo;
    let progress_rate = easing_slope * playback_rate;
    let derivatives: Vec<_> = node
        .children
        .iter()
        .enumerate()
        .map(|(index, child)| {
            let a = before_positions[index];
            let b = after_positions[index];
            let before_visual = sample_with_overlays(index, &before_positions, before[index]);
            let after_visual = sample_with_overlays(index, &after_positions, after[index]);
            let layout = motion_rect_derivative(a, b, delta);
            let transformed = motion_corner_derivative(
                transformed_corners(a, before_visual, state),
                transformed_corners(b, after_visual, state),
                delta,
            );
            let key = (node.id, child.id);
            let rendered = MotionViewSample {
                time: now,
                parent: bounds,
                density,
                rect: positions[index],
                translation_px: {
                    let runtime = state.view_translation.get(child.id).copied().unwrap_or([0.0; 2]);
                    let authored = visuals[index].transform.map_or([0.0; 2], |(spec, _)| [spec.tx_dp, spec.ty_dp]);
                    [(runtime[0] + authored[0]) * density, (runtime[1] + authored[1]) * density]
                },
                corners: transformed_corners(positions[index], visuals[index], state),
                visual: visuals[index],
                independent: independent.iter().any(|(target, _, _)| *target == child.id),
            };
            let mut layout_speed = layout.map(|value| value * progress_rate);
            let mut transformed_speed = transformed.map(|point| point.map(|v| v * progress_rate));
            if let Some(previous) = state.motion_layout_derivatives.get(&key) {
                let previous = previous.rendered;
                let elapsed = (now - previous.time) as f32;
                let independent = rendered.independent || previous.independent;
                let transform_cycle = time_values.iter().any(|(track, _)| {
                    track.target == child.id
                        && !matches!(track.property, MotionProperty::Alpha | MotionProperty::Elevation | MotionProperty::TranslationZ | MotionProperty::Progress | MotionProperty::Custom(_))
                });
                if elapsed > 0.0 && !frame.reduced_motion() {
                    if independent {
                        layout_speed = motion_rect_derivative(previous.rect, rendered.rect, elapsed);
                    }
                    if independent || transform_cycle {
                        transformed_speed =
                            motion_corner_derivative(previous.corners, rendered.corners, elapsed);
                    }
                }
            }
            if frame.reduced_motion() {
                layout_speed = [0.0; 4];
                transformed_speed = [[0.0; 2]; 3];
            }
            (key, MotionViewDerivatives { layout, transformed, layout_speed, transformed_speed, rendered })
        })
        .collect();
    state.motion_animated_view_progress.retain(|(scene, _), _| *scene != node.id);
    state.motion_animated_view_progress.extend(visuals.iter().filter_map(|visual|
        visual.animated_progress.map(|progress| ((node.id, visual.node_id), progress))));
    if let Some((scene, progress)) = nested_independent_progress(node, state)
        && scene == node.id
    {
        state.motion_animated_view_progress.insert((scene, node.id), progress);
    }
    // AndroidX's progress splines call setProgress(float) directly when the
    // target is a MotionLayout. Apply the value before rendering that child.
    for visual in &visuals {
        if visual.node_id != node.id && let Some(progress) = visual.animated_progress
            && state.motion_scenes.contains_key(visual.node_id)
        {
            state.seek_motion_progress(visual.node_id, progress, true);
        }
    }
    state.motion_rendered_poses.extend(derivatives.iter().map(|(key, value)| (*key, value.rendered)));
    state.motion_layout_derivatives.extend(derivatives);
    // Independent controllers use their own KeyTrigger state. Direct-child
    // collision rectangles can be compared after this frame's visual samples
    // have been assembled, including animated transforms when requested.
    let mut independent_prior_poses: HashMap<_, _> = state.motion_independent_views.iter()
        .filter_map(|(&(owner, target), animation)| (owner == node.id).then_some((target, (animation.order, animation.collision_pose))))
        .collect();
    independent_prior_poses.extend(completed_independent_collisions.iter()
        .map(|(target, animation)| (*target, (animation.order, animation.collision_pose))));
    let completed_terminal_poses: HashMap<_, _> = completed_independent_collisions.iter().filter_map(|(target, animation)| {
        let target = *target;
        let moving = node.children.iter().position(|child| child.id == target)?;
        let progress = motion_view_adjusted_progress(animation.transition, target,
            animation.transition.easing.sample_interpolator(animation.progress));
        let mut final_positions = positions.clone();
        if let Some(track) = animation.transition.position_tracks.iter().find(|track| track.target.is_empty() || track.target == target) {
            let (base, parent) = animation.position_baseline.unwrap_or((positions[moving], bounds));
            final_positions[moving] = layout_position(track.sample(base, base, parent, MotionPathArc::Unspecified, false, progress));
        }
        let mut final_overlays = independent.clone();
        final_overlays.push((target, animation.transition, progress));
        let mut final_time_values = independent_time_values.clone();
        final_time_values.extend(animation.time_values.iter().map(|(&property, &value)| (target, property, value)));
        let mut final_custom = HashMap::new();
        for &track in animation.transition.custom_tracks.iter().rev().filter(|track| track.target.is_empty() || track.target == target) {
            if track.keys.is_empty() { continue; }
            let track = MotionCustomTrack { start: None, end: None, ..track };
            if let Some(value) = track.sample(progress, density, font_scale) { final_custom.insert(track.name, value); }
        }
        for (&property, &value) in &animation.time_values {
            if let MotionProperty::Custom(name) = property { final_custom.insert(name, value); }
        }
        for track in animation.transition.cycles.iter().filter(|track| track.target.is_empty() || track.target == target) {
            if let MotionProperty::Custom(name) = track.property {
                final_custom.insert(name, MotionCustomValue::Float(track.sample(progress, density, font_scale)));
            }
        }
        let moving_visual = sample_visual(moving, &final_positions, child_progress[moving], state,
            &final_overlays, &final_time_values, &independent_tangents, Some(&final_custom));
        Some((target, (animation.order, final_positions[moving], collision_rect(final_positions[moving], moving_visual, bounds, state))))
    }).collect();
    let mut independent_collisions: Vec<_> = state.motion_independent_views.iter().filter_map(|(&(owner, target), animation)| {
        if owner != node.id { return None; }
        let progress = motion_view_adjusted_progress(animation.transition, target,
            animation.transition.easing.sample_interpolator(animation.progress));
        let Some(moving) = node.children.iter().position(|child| child.id == target) else {
            let samples = animation.triggers.iter().enumerate().filter_map(|(index, (trigger, _))|
                motion_nested_animated_collision(*trigger, node, target, bounds, &positions, &visuals, state).map(|intersects| (index, intersects))).collect();
            return Some((animation.order, target, progress, samples));
        };
        let samples: Vec<_> = animation.triggers.iter().enumerate().filter_map(|(index, (trigger, _))| {
            let Some(other) = node.children.iter().position(|child| Some(child.id) == trigger.collision) else {
                return motion_view_nested_collision(*trigger, node, positions[moving], visuals[moving], None, bounds, state).map(|intersects| (index, intersects));
            };
            let rect = |index| if trigger.post_layout { collision_rect(positions[index], visuals[index], bounds, state) } else { positions[index] };
            // Controllers later in AndroidX's animation list have not yet
            // advanced on this frame. Use their last sampled pose when known.
            let other_rect = independent_prior_poses.get(&node.children[other].id)
                .filter(|(order, _)| *order > animation.order)
                .and_then(|(_, previous)| *previous)
                .or_else(|| completed_terminal_poses.get(&node.children[other].id).filter(|(order, _, _)| *order < animation.order).map(|(_, layout, transformed)| (*layout, *transformed)))
                .map_or_else(|| rect(other), |(layout, transformed)| if trigger.post_layout { transformed } else { layout });
            let overlap = rect(moving).intersect(other_rect);
            Some((index, overlap.width > 0.0 && overlap.height > 0.0))
        }).collect();
        Some((animation.order, target, progress, samples))
    }).collect();
    independent_collisions.sort_by_key(|(order, _, _, _)| *order);
    completed_independent_collisions.sort_by_key(|(_, animation)| animation.order);
    let mut collision_events = Vec::new();
    for (target, mut animation) in completed_independent_collisions {
        let progress = motion_view_adjusted_progress(animation.transition, target,
            animation.transition.easing.sample_interpolator(animation.progress));
        let Some(&(order, moving_layout, moving_transformed)) = completed_terminal_poses.get(&target) else {
            for (index, (trigger, tracker)) in animation.triggers.iter_mut().enumerate() {
                if let Some(intersects) = motion_nested_animated_collision(*trigger, node, target, bounds, &positions, &visuals, state) {
                    let [cross, positive, negative] = tracker.evaluate_collision(intersects);
                    if cross || positive || negative {
                        independent_trigger_events.push((animation.order, index, MotionTriggerEvent { scene: node.id, trigger: *trigger, progress, cross, positive, negative }));
                    }
                }
            }
            continue;
        };
        for (index, (trigger, tracker)) in animation.triggers.iter_mut().enumerate() {
            let Some(other) = node.children.iter().position(|child| Some(child.id) == trigger.collision) else {
                let Some(slot) = node.children.iter().position(|child| child.id == target) else { continue };
                if let Some(intersects) = motion_view_nested_collision(*trigger, node, moving_layout,
                    visuals[slot], Some(moving_transformed), bounds, state) {
                    let [cross, positive, negative] = tracker.evaluate_collision(intersects);
                    if cross || positive || negative {
                        independent_trigger_events.push((animation.order, index, MotionTriggerEvent { scene: node.id, trigger: *trigger, progress, cross, positive, negative }));
                    }
                }
                continue;
            };
            let moving_rect = if trigger.post_layout { moving_transformed } else { moving_layout };
            let other_rect = independent_prior_poses.get(&node.children[other].id)
                .filter(|(order, _)| *order > animation.order)
                .and_then(|(_, previous)| *previous)
                .or_else(|| completed_terminal_poses.get(&node.children[other].id).filter(|(other_order, _, _)| *other_order < order).map(|(_, layout, transformed)| (*layout, *transformed)))
                .map_or_else(|| if trigger.post_layout { collision_rect(positions[other], visuals[other], bounds, state) } else { positions[other] },
                    |(layout, transformed)| if trigger.post_layout { transformed } else { layout });
            let overlap = moving_rect.intersect(other_rect);
            let [cross, positive, negative] = tracker.evaluate_collision(overlap.width > 0.0 && overlap.height > 0.0);
            if cross || positive || negative {
                independent_trigger_events.push((animation.order, index, MotionTriggerEvent { scene: node.id, trigger: *trigger, progress, cross, positive, negative }));
            }
        }
    }
    for (order, target, progress, samples) in independent_collisions {
        if let Some(animation) = state.motion_independent_views.get_mut(&(node.id, target)) {
            for (index, intersects) in samples {
                let (trigger, tracker) = &mut animation.triggers[index];
                let [cross, positive, negative] = tracker.evaluate_collision(intersects);
                if cross || positive || negative {
                    independent_trigger_events.push((order, index, MotionTriggerEvent { scene: node.id, trigger: *trigger, progress, cross, positive, negative }));
                }
            }
        }
    }
    for (index, child) in node.children.iter().enumerate() {
        let pose = (positions[index], collision_rect(positions[index], visuals[index], bounds, state));
        if let Some(animation) = state.motion_independent_views.get_mut(&(node.id, child.id)) {
            animation.collision_pose = Some(pose);
        }
    }
    let temporary_collisions: Vec<_> = state.motion_set_animations.get(node.id).map_or_else(Vec::new, |animation| {
        animation.triggers.iter().enumerate().filter_map(|(index, (trigger, _))| {
            let moving = node.children.iter().position(|child| child.id == trigger.target)?;
            let Some(other) = node.children.iter().position(|child| Some(child.id) == trigger.collision) else {
                return motion_view_nested_collision(*trigger, node, positions[moving], visuals[moving], None, bounds, state)
                    .map(|intersects| (index, child_progress[moving], intersects));
            };
            let rect = |index| if trigger.post_layout { collision_rect(positions[index], visuals[index], bounds, state) } else { positions[index] };
            let overlap = rect(moving).intersect(rect(other));
            Some((index, child_progress[moving], overlap.width > 0.0 && overlap.height > 0.0))
        }).collect()
    });
    if let Some(animation) = state.motion_set_animations.get_mut(node.id) {
        for (index, progress, intersects) in temporary_collisions {
            let (trigger, tracker) = &mut animation.triggers[index];
            let [cross, positive, negative] = tracker.evaluate_collision(intersects);
            if cross || positive || negative {
                collision_events.push(MotionTriggerEvent { scene: node.id, trigger: *trigger, progress, cross, positive, negative });
            }
        }
    }
    for (trigger, tracker) in &mut completed_temporary_triggers {
        let trigger = *trigger;
        let Some(moving) = node.children.iter().position(|child| child.id == trigger.target) else { continue };
        let Some(other) = node.children.iter().position(|child| Some(child.id) == trigger.collision) else {
            if let Some(intersects) = motion_view_nested_collision(trigger, node, positions[moving], visuals[moving], None, bounds, state) {
                let [cross, positive, negative] = tracker.evaluate_collision(intersects);
                if cross || positive || negative { collision_events.push(MotionTriggerEvent { scene: node.id, trigger, progress: 1.0, cross, positive, negative }); }
            }
            continue;
        };
        let rect = |index| if trigger.post_layout { collision_rect(positions[index], visuals[index], bounds, state) } else { positions[index] };
        let overlap = rect(moving).intersect(rect(other));
        let [cross, positive, negative] = tracker.evaluate_collision(overlap.width > 0.0 && overlap.height > 0.0);
        if cross || positive || negative {
            collision_events.push(MotionTriggerEvent { scene: node.id, trigger, progress: 1.0, cross, positive, negative });
        }
    }
    independent_trigger_events.sort_by_key(|(order, index, _)| (*order, *index));
    for (_, _, event) in independent_trigger_events {
        if state.motion_trigger_events.len() == 256 { state.motion_trigger_events.pop_front(); }
        state.motion_trigger_events.push_back(event);
        for (fired, transition) in [event.negative, event.positive, event.cross].into_iter().zip(event.trigger.view_transitions) {
            if fired && let Some(transition) = transition
                && state.run_motion_view_transition_on(node.id, transition, Some(&[event.trigger.receiver]), false) {
                frame.wake_at(frame.time() + 1.0 / 60.0);
            }
        }
    }
    for event in collision_events {
        if state.motion_trigger_events.len() == 256 { state.motion_trigger_events.pop_front(); }
        state.motion_trigger_events.push_back(event);
        for (fired, transition) in [event.negative, event.positive, event.cross].into_iter().zip(event.trigger.view_transitions) {
            if fired && let Some(transition) = transition
                && state.run_motion_view_transition_on(node.id, transition, Some(&[event.trigger.receiver]), false) {
                frame.wake_at(frame.time() + 1.0 / 60.0);
            }
        }
    }
    // MotionLayout interpolates controllers in child order; each controller
    // fires its own keys before the next child's controller is visited.
    let active_pair = state.motion_transitions.get(node.id).map(|(edges, active)| {
        let slots = state.motion_playback.get(node.id).map_or((0, 0), |p| p.responsive_slots);
        (*active, slots.0 * (1 + edges[*active].end_variants.len()) + slots.1)
    });
    state.refresh_motion_trigger_patterns(node.id, scene);
    let mut trigger_order: Vec<_> = scene.key_triggers.iter().enumerate().filter_map(|(index, trigger)| {
        if state.motion_trigger_pattern_matches.get(&(node.id, index)) == Some(&false) { return None; }
        let child = node.children.iter().position(|child| child.id == trigger.target)?;
        let order = active_pair.and_then(|(edge, pair)| state.motion_trigger_key_order.get(&(node.id, edge, pair, index)).copied()).unwrap_or((0, false));
        Some((child, order, index))
    }).collect();
    trigger_order.sort_by_key(|&(child, order, _)| (child, order));
    for (_, _, index) in trigger_order {
        let trigger = scene.key_triggers[index];
        if let Some(slot) = node
            .children
            .iter()
            .position(|child| child.id == trigger.target)
        {
            let progress = child_progress[slot];
            let intersection = trigger.collision.and_then(|id| {
                if let Some(other) = node.children.iter().position(|child| child.id == id) {
                        let rect = |index| {
                            if trigger.post_layout {
                                collision_rect(positions[index], visuals[index], bounds, state)
                            } else {
                                positions[index]
                            }
                        };
                        let overlap = rect(slot).intersect(rect(other));
                        Some(overlap.width > 0.0 && overlap.height > 0.0)
                } else if id == node.id {
                    // AndroidX compares the child's parent-local rectangle with
                    // the MotionLayout's own rectangle in its parent space.
                    // The host-provided bounds supply that root position.
                    let moving = if trigger.post_layout { collision_rect(positions[slot], visuals[slot], bounds, state) }
                        else { Rect { x: positions[slot].x - bounds.x, y: positions[slot].y - bounds.y, ..positions[slot] } };
                    let parent_origin = state.motion_parent_bounds.len().checked_sub(2)
                        .and_then(|_| state.motion_root_parent_origins.get(node.id)).copied().unwrap_or([0.0, 0.0]);
                    let root = if trigger.post_layout {
                        let transform = node.view_transform().map(|tr| {
                            let pivot = [tr.px.resolve(bounds.width, state), tr.py.resolve(bounds.height, state)];
                            (tr, pivot)
                        });
                        let visual = MotionChildVisual { node_id: node.id, transform, ..visuals[slot] };
                        collision_rect(bounds, visual, Rect { x: parent_origin[0], y: parent_origin[1], ..bounds }, state)
                    } else { Rect { x: bounds.x - parent_origin[0], y: bounds.y - parent_origin[1], ..bounds } };
                    let overlap = moving.intersect(root);
                    Some(overlap.width > 0.0 && overlap.height > 0.0)
                } else {
                    state.motion_collision_bounds.get(&(node.id, id)).map(|&(local, transformed, _)| {
                        let moving = if trigger.post_layout { collision_rect(positions[slot], visuals[slot], bounds, state) }
                            else { Rect { x: positions[slot].x - bounds.x, y: positions[slot].y - bounds.y, ..positions[slot] } };
                        let overlap = moving.intersect(if trigger.post_layout { transformed } else { local });
                        overlap.width > 0.0 && overlap.height > 0.0
                    })
                }
            });
            let representative = state.motion_transitions.get(node.id).map_or(index, |(edges, active)| {
                let slots = state.motion_playback.get(node.id).map_or((0, 0), |p| p.responsive_slots);
                let pair = slots.0 * (1 + edges[*active].end_variants.len()) + slots.1;
                state.motion_trigger_key_groups.get(&(node.id, *active, pair, index)).copied().unwrap_or(index)
            });
            let tracker = state
                .motion_trigger_states
                .entry((node.id, representative))
                .or_default();
            let [cross, positive, negative] = match intersection {
                Some(intersects) => tracker.evaluate_collision(intersects),
                None if trigger.collision.is_none() => tracker.evaluate(trigger, progress),
                None => continue,
            };
            if cross || positive || negative {
                if state.motion_trigger_events.len() == 256 {
                    state.motion_trigger_events.pop_front();
                }
                state.motion_trigger_events.push_back(MotionTriggerEvent {
                    scene: node.id,
                    trigger,
                    progress,
                    cross,
                    positive,
                    negative,
                });
                for (fired, transition) in [negative, positive, cross]
                    .into_iter()
                    .zip(trigger.view_transitions)
                {
                    if fired
                        && let Some(transition) = transition
                        && state.run_motion_view_transition_on(
                            node.id,
                            transition,
                            Some(&[trigger.receiver]),
                            false,
                        )
                    {
                        frame.wake_at(frame.time() + 1.0 / 60.0);
                    }
                }
            }
        }
    }
    if let Some(mut animation) = retained_temporary
        && state.motion_playback.get(node.id).is_some_and(|p| p.completed_temporary_duration.is_some()
            && p.target.is_none() && p.drag.is_none() && p.nested_scroll.is_none())
        && !state.motion_set_animations.contains_key(node.id) {
        animation.triggers = completed_temporary_triggers;
        state.motion_finished_temporary.insert(node.id, animation);
    }
    Some((positions, visuals))
}

pub(super) fn contains_transformed_point(
    rect: Rect,
    visual: MotionChildVisual,
    state: &LayoutState,
    point: [f32; 2],
) -> bool {
    #[cfg(any(feature = "gles", target_arch = "wasm32"))]
    if let Some((tr, pivot)) = visual.transform
        && (tr.rot_x_deg.abs() > 1e-4 || tr.rot_y_deg.abs() > 1e-4)
    {
        let translation = state.view_translation.get(visual.node_id).copied().unwrap_or([0.0; 2]);
        let scale = state.view_scale.get(visual.node_id).copied().unwrap_or([1.0; 2]);
        let camera = crate::projective::ProjectiveTransform::camera_view(
            pivot.map(f64::from),
            [state.dp(tr.tx_dp + translation[0]) as f64, state.dp(tr.ty_dp + translation[1]) as f64],
            [(tr.sx * scale[0]) as f64, (tr.sy * scale[1]) as f64],
            [tr.rot_x_deg as f64, tr.rot_y_deg as f64, tr.rot_deg as f64], state.view_camera_projection_distance(visual.node_id));
        return camera.and_then(|matrix| matrix.inverse())
            .and_then(|inverse| inverse.map([(point[0] - rect.x) as f64, (point[1] - rect.y) as f64]))
            .is_some_and(|[x, y]| (0.0..rect.width as f64).contains(&x) && (0.0..rect.height as f64).contains(&y));
    }
    let [origin, right, bottom] = transformed_corners(rect, visual, state);
    let u = [right[0] - origin[0], right[1] - origin[1]];
    let v = [bottom[0] - origin[0], bottom[1] - origin[1]];
    let determinant = u[0] * v[1] - u[1] * v[0];
    if determinant.abs() <= f32::EPSILON {
        return false;
    }
    let delta = [point[0] - origin[0], point[1] - origin[1]];
    let x = (delta[0] * v[1] - delta[1] * v[0]) / determinant;
    let y = (u[0] * delta[1] - u[1] * delta[0]) / determinant;
    (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y)
}

fn transformed_corners(rect: Rect, visual: MotionChildVisual, state: &LayoutState) -> [[f32; 2]; 3] {
    let transform = motion_point_transform(rect, visual, state);
    [[0.0, 0.0], [rect.width, 0.0], [0.0, rect.height]].map(|point| {
        let [x, y] = transform(point);
        [rect.x + x, rect.y + y]
    })
}

fn motion_point_transform(
    rect: Rect,
    visual: MotionChildVisual,
    state: &LayoutState,
) -> impl Fn([f32; 2]) -> [f32; 2] + use<> {
    let [rtx, rty] = state
        .view_translation
        .get(visual.node_id)
        .copied()
        .unwrap_or([0.0; 2]);
    let [rsx, rsy] = state
        .view_scale
        .get(visual.node_id)
        .copied()
        .unwrap_or([1.0; 2]);
    let (pivot, translation, scale, angle) = visual.transform.map_or(
        (
            [rect.width * 0.5, rect.height * 0.5],
            [rtx, rty],
            [rsx, rsy],
            0.0,
        ),
        |(tr, pivot)| {
            (
                pivot,
                [tr.tx_dp + rtx, tr.ty_dp + rty],
                [tr.sx * rsx, tr.sy * rsy],
                tr.rot_deg,
            )
        },
    );
    let (sin, cos) = angle.to_radians().sin_cos();
    let [tx, ty] = translation.map(|value| state.dp(value));
    move |[x, y]| {
        let dx = (x - pivot[0]) * scale[0];
        let dy = (y - pivot[1]) * scale[1];
        [
            pivot[0] + tx + cos * dx - sin * dy,
            pivot[1] + ty + sin * dx + cos * dy,
        ]
    }
}

fn motion_view_nested_collision(
    trigger: MotionKeyTrigger, node: &Node, moving: Rect, visual: MotionChildVisual, transformed: Option<Rect>, bounds: Rect, state: &LayoutState,
) -> Option<bool> {
    let target = trigger.collision?;
    let moving = if trigger.post_layout { transformed.unwrap_or_else(|| collision_rect(moving, visual, bounds, state)) }
        else { Rect { x: moving.x - bounds.x, y: moving.y - bounds.y, ..moving } };
    let other = if target == node.id {
        let parent_origin = state.motion_parent_bounds.len().checked_sub(2)
            .and_then(|_| state.motion_root_parent_origins.get(node.id)).copied().unwrap_or([0.0, 0.0]);
        if trigger.post_layout {
            let transform = node.view_transform().map(|tr| {
                let pivot = [tr.px.resolve(bounds.width, state), tr.py.resolve(bounds.height, state)];
                (tr, pivot)
            });
            let root_visual = MotionChildVisual { node_id: node.id, transform, ..visual };
            collision_rect(bounds, root_visual, Rect { x: parent_origin[0], y: parent_origin[1], ..bounds }, state)
        } else { Rect { x: bounds.x - parent_origin[0], y: bounds.y - parent_origin[1], ..bounds } }
    } else {
        let (local, transformed, _) = *state.motion_collision_bounds.get(&(node.id, target))?;
        if trigger.post_layout { transformed } else { local }
    };
    let overlap = moving.intersect(other);
    Some(overlap.width > 0.0 && overlap.height > 0.0)
}

fn motion_nested_animated_collision(
    trigger: MotionKeyTrigger, node: &Node, target: &str, bounds: Rect, positions: &[Rect], visuals: &[MotionChildVisual], state: &LayoutState,
) -> Option<bool> {
    let other = trigger.collision?;
    let (moving_local, moving_transformed, _) = *state.motion_collision_bounds.get(&(node.id, target))?;
    let moving = if trigger.post_layout { moving_transformed } else { moving_local };
    let other = if let Some(index) = node.children.iter().position(|child| child.id == other) {
        if trigger.post_layout { collision_rect(positions[index], visuals[index], bounds, state) }
        else { Rect { x: positions[index].x - bounds.x, y: positions[index].y - bounds.y, ..positions[index] } }
    } else {
        let (local, transformed, _) = *state.motion_collision_bounds.get(&(node.id, other))?;
        if trigger.post_layout { transformed } else { local }
    };
    let overlap = moving.intersect(other);
    Some(overlap.width > 0.0 && overlap.height > 0.0)
}

fn collision_rect(
    rect: Rect,
    visual: MotionChildVisual,
    parent: Rect,
    state: &LayoutState,
) -> Rect {
    #[cfg(any(feature = "gles", target_arch = "wasm32"))]
    if let Some((tr, pivot)) = visual.transform
        && (tr.rot_x_deg.abs() > 1e-4 || tr.rot_y_deg.abs() > 1e-4)
    {
        let translation = state.view_translation.get(visual.node_id).copied().unwrap_or([0.0; 2]);
        let scale = state.view_scale.get(visual.node_id).copied().unwrap_or([1.0; 2]);
        if let Some(camera) = crate::projective::ProjectiveTransform::camera_view(
            pivot.map(f64::from),
            [state.dp(tr.tx_dp + translation[0]) as f64, state.dp(tr.ty_dp + translation[1]) as f64],
            [(tr.sx * scale[0]) as f64, (tr.sy * scale[1]) as f64],
            [tr.rot_x_deg as f64, tr.rot_y_deg as f64, tr.rot_deg as f64], state.view_camera_projection_distance(visual.node_id))
            && let Some(mapped) = camera.map_rect([
                (rect.x - parent.x) as f64, (rect.y - parent.y) as f64,
                rect.width as f64, rect.height as f64,
            ])
        {
            return Rect { x: mapped[0] as f32, y: mapped[1] as f32,
                width: mapped[2] as f32, height: mapped[3] as f32 };
        }
    }
    let transform = motion_point_transform(rect, visual, state);
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    // AndroidX passes the parent-space rectangle to the view's local matrix.
    for x in [rect.x - parent.x, rect.x + rect.width - parent.x] {
        for y in [rect.y - parent.y, rect.y + rect.height - parent.y] {
            let [x, y] = transform([x, y]);
            lo = [lo[0].min(x), lo[1].min(y)];
            hi = [hi[0].max(x), hi[1].max(y)];
        }
    }
    Rect {
        x: lo[0],
        y: lo[1],
        width: hi[0] - lo[0],
        height: hi[1] - lo[1],
    }
}

// AndroidX's transitionToState unknown-start branch uses the signed stagger
// directly and ranks views by final x+y, unlike the ordinary transition path.
fn stagger_unknown_start(stagger: f32, endpoints: &[Rect], values: &mut [f32]) {
    if stagger == 0.0 || !(-1.0..1.0).contains(&stagger) { return; }
    let (min, max) = endpoints.iter().take(values.len()).map(|rect| rect.x + rect.y)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), value| (min.min(value), max.max(value)));
    if max <= min { return; }
    for (rect, value) in endpoints.iter().zip(values.iter_mut()) {
        let offset = stagger * (1.0 - (rect.x + rect.y - min) / (max - min));
        if *value < offset { *value = 0.0; }
        if *value > offset && *value < 1.0 { *value = ((*value - offset) / (1.0 - stagger)).min(1.0); }
    }
}

fn stagger_progress(scene: MotionScene, override_weights: Option<&[Option<f32>]>, endpoints: &[Rect], values: &mut [f32]) {
    let stagger = scene.stagger.abs();
    if !(0.0..1.0).contains(&stagger) || stagger == 0.0 {
        return;
    }
    let weights = override_weights.unwrap_or(scene.stagger_weights);
    let explicit = weights.iter().any(Option::is_some);
    let flipped = scene.stagger < 0.0;
    let rank = |index: usize| {
        if explicit {
            weights
                .get(index)
                .copied()
                .flatten()
                .map(|weight| if flipped { -weight } else { weight })
        } else {
            let rect = endpoints[index];
            Some(if flipped {
                rect.y - rect.x
            } else {
                rect.y + rect.x
            })
        }
    };
    let (min, max) = (0..values.len())
        .filter_map(rank)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), v| {
            (min.min(v), max.max(v))
        });
    if max <= min {
        return;
    }
    for (index, value) in values.iter_mut().enumerate() {
        if let Some(rank) = rank(index) {
            let offset = stagger * (1.0 - (rank - min) / (max - min));
            if *value < offset {
                *value = 0.0;
            } else if *value < 1.0 {
                *value = ((*value - offset) / (1.0 - stagger)).min(1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn view_camera_distance_uses_android_density_dpi_conversion() {
        use super::LayoutState;
        let mut state=LayoutState::default();
        assert_eq!(state.view_camera_projection_distance("child"),576.0);
        assert!(state.set_view_camera_distance("child",-2560.0));
        assert_eq!(state.view_camera_projection_distance("child"),1152.0);
        state.density=2.0;
        assert_eq!(state.view_camera_projection_distance("child"),1152.0);
        assert_eq!(state.view_camera_distance("child"),5120.0);
        assert!(!state.set_view_camera_distance("child",0.0));
        assert!(!state.set_view_camera_distance("child",f32::NAN));
        state.reset_view_camera_distance("child");
        assert_eq!(state.view_camera_projection_distance("child"),576.0);
    }

    #[cfg(feature = "gles")]
    #[test]
    fn post_layout_collision_bounds_include_y_perspective() {
        use super::{collision_rect, contains_transformed_point, LayoutState, MotionChildVisual, Rect, TransformPivot, ViewTransformSpec, Visibility};
        let tr = ViewTransformSpec { tx_dp: 0.0, ty_dp: 0.0, sx: 1.0, sy: 1.0,
            rot_deg: 0.0, rot_x_deg: 0.0, rot_y_deg: 60.0,
            px: TransformPivot::Center, py: TransformPivot::Center };
        let visual = MotionChildVisual { node_id: "target", visibility: Visibility::Visible, alpha: 1.0,
            elevation: None, depth: 0.0, base_elevation: 0.0, translation_z: 0.0,
            background_color: None, text_color: None, progress: None, animated_progress: None,
            clip_child: false, transform: Some((tr, [50.0, 50.0])) };
        let bounds = Rect { x: 0.0, y: 0.0, width: 100.0, height: 100.0 };
        let mapped = collision_rect(bounds, visual, bounds, &LayoutState::default());
        assert!((mapped.x - 22.9678).abs() < 0.001);
        assert!((mapped.x + mapped.width - 73.2520).abs() < 0.001);
        assert!((mapped.y + 4.0643).abs() < 0.001);
        let state = LayoutState::default();
        assert!(contains_transformed_point(bounds, visual, &state, [50.0, 50.0]));
        assert!(!contains_transformed_point(bounds, visual, &state, [72.0, 104.0]));
        assert!(!contains_transformed_point(bounds, visual, &state, [10.0, 50.0]));
    }

    #[test]
    fn zero_area_cycle_matches_androidx_nonfinite_samples() {
        use super::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionWave};
        for periods in [[0.0, 0.0, 0.0], [1.0, -1.0, 1.0]] {
            let keys: Vec<_> = periods.into_iter().enumerate().map(|(index, period)| MotionCycleKey {
                progress: index as f32 * 0.5, amplitude: MotionCustomValue::Float(1.0), period, offset: 0.0, phase: 0.0,
            }).collect();
            let track = MotionCycleTrack { target: "child", property: MotionProperty::Alpha,
                wave: MotionWave::Sin, linear: false, keys: &[] };
            for progress in [0.0, 0.5, 1.0] {
                assert!(track.sample_with_keys(&keys, None, MotionWave::Sin, false, progress, 1.0, 1.0).abs() < 0.00001);
            }
            for progress in [0.25, 0.75] {
                assert!(track.sample_with_keys(&keys, None, MotionWave::Sin, false, progress, 1.0, 1.0).is_nan());
                assert!(track.sample_with_keys(&keys, None, MotionWave::Square, false, progress, 1.0, 1.0).is_nan());
            }
        }
    }

    #[test]
    fn negative_cycle_period_matches_androidx_oscillator() {
        use super::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionWave};
        let track = MotionCycleTrack { target: "child", property: MotionProperty::Alpha,
            wave: MotionWave::Sin, linear: false, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(1.0), period: -1.0, offset: 0.0, phase: 0.0 }] };
        for (progress, expected) in [(0.125, -0.86602539), (0.25, 0.86602545), (0.375, 0.0), (0.625, 0.70710701), (0.75, 0.86602521)] {
            let actual = track.sample(progress, 1.0, 1.0);
            assert!((actual - expected).abs() < 0.00001, "{progress}: {actual}");
        }
    }

    #[test]
    fn cycle_implicit_endpoint_insertion_matches_androidx() {
        use super::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionWave};
        let track = MotionCycleTrack { target: "child", property: MotionProperty::Alpha,
            wave: MotionWave::Sin, linear: false, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(1.0), period: 1.0, offset: 0.0, phase: 0.0 }] };
        for (progress, expected) in [(0.125, 0.86602539), (0.25, -0.86602545), (0.375, 0.0), (0.625, -0.70710701), (0.75, -0.86602521)] {
            let actual = track.sample(progress, 1.0, 1.0);
            assert!((actual - expected).abs() < 0.00001, "{progress}: {actual}");
        }
    }

    #[test]
    fn cycle_integer_frames_compare_at_androidx_double_precision() {
        use super::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionWave};
        for (frame, expected) in [(0.3, -0.46472287), (0.5, 0.0), (0.7, -0.79801738)] {
            let key = MotionCycleKey { progress: frame, amplitude: MotionCustomValue::Float(1.0),
                period: 1.0, offset: 0.0, phase: 0.0 };
            let track = MotionCycleTrack { target: "child", property: MotionProperty::Alpha,
                wave: MotionWave::Sin, linear: false, keys: &[] };
            let actual = track.sample_with_keys(&[key], None, MotionWave::Sin, false, frame, 1.0, 1.0);
            assert!((actual - expected).abs() < 0.00001, "frame {frame}: {actual}");
        }
    }

    #[test]
    fn fast_cycle_keeps_androidx_double_phase_precision() {
        use super::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionWave};
        let track = MotionCycleTrack { target: "child", property: MotionProperty::Alpha,
            wave: MotionWave::Sin, linear: false, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(1.0), period: 100000.0, offset: 0.0, phase: 0.0 }] };
        for (progress, expected) in [(0.1234567, -0.96908891), (0.2345678, 0.48256058), (0.654321, -0.26729682)] {
            let actual = track.sample(progress, 1.0, 1.0);
            assert!((actual - expected).abs() < 0.00001, "{progress}: {actual} != {expected}");
        }
    }

    #[test]
    fn fast_custom_cycle_keeps_androidx_double_phase_precision() {
        use super::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionWave};
        let track = MotionCycleTrack { target: "child", property: MotionProperty::Alpha,
            wave: MotionWave::Custom(&[0.0, 0.1, 1.0, 0.0]), linear: false,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(1.0),
                period: 100000.0, offset: 0.0, phase: 0.0 }] };
        for (progress, expected) in [(0.1234567, 0.68032646), (0.2345678, 0.32407287), (0.654321, 0.04013638)] {
            let actual = track.sample(progress, 1.0, 1.0);
            assert!((actual - expected).abs() < 0.00001, "{progress}: {actual} != {expected}");
        }
    }

    #[test]
    fn position_track_can_sample_a_runtime_selected_key_subset() {
        use super::{MotionPathArc, MotionPositionKey, MotionPositionMode, MotionPositionTrack};
        use crate::Rect;
        let track = MotionPositionTrack { target: "child", start_easing: None, linear: true, keys: &[] };
        let key = MotionPositionKey { time: 0.5, mode: MotionPositionMode::Parent,
            arc: MotionPathArc::Unspecified, easing: None, x: Some(0.75), y: Some(0.0), width: None, height: None };
        let selected = vec![key];
        let start = Rect { x: 0.0, y: 0.0, width: 10.0, height: 10.0 };
        let end = Rect { x: 100.0, ..start };
        let parent = Rect { width: 200.0, height: 100.0, ..start };
        let selected_x = track.sample_with_keys(&selected, start, end, parent, MotionPathArc::Unspecified, false, 0.5).x;
        let default_x = track.sample(start, end, parent, MotionPathArc::Unspecified, false, 0.5).x;
        assert_eq!((selected_x, default_x), (142.0, 50.0));
    }

    #[test]
    fn java_pattern_case_insensitivity_is_ascii_by_default() {
        use super::motion_java_pattern;
        for expression in [r"(?i)k", r"(?i:k)", r"(?im)k", r"(?mi:k)", r"(?isx:k)", r"(?im-s)k", r"(?i-s:k)"] {
            let pattern = regex::Regex::new(&format!(r"\A(?:{})\z", motion_java_pattern(expression))).unwrap();
            assert!(pattern.is_match("k") && pattern.is_match("K"));
            assert!(!pattern.is_match("K"));
        }
        let pattern = regex::Regex::new(&format!(r"\A(?:{})\z", motion_java_pattern(r"(?i:é)"))).unwrap();
        assert!(pattern.is_match("é"));
        assert!(!pattern.is_match("É"));
    }

    #[test]
    fn keyframe_easing_preserves_schlick_and_spline_extrapolation() {
        use super::{sample_extended_spline, MotionEasing, MotionPositionTrack};
        let track = MotionPositionTrack { target: "child", start_easing: Some(MotionEasing::Schlick(2.0, 0.5)), linear: true, keys: &[] };
        assert!((track.eased_progress(-0.2) + 1.0 / 12.0).abs() < 0.00001);
        assert!((track.eased_progress(1.2) - 1.0 / 12.0).abs() < 0.00001);
        let values = &[0.2, 0.8];
        let track = MotionPositionTrack { start_easing: Some(MotionEasing::Spline(values)), ..track };
        for progress in [-0.2, 0.0, 1.0, 1.2] {
            assert!((track.eased_progress(progress) - sample_extended_spline(values, progress)).abs() < 0.00001);
        }
        assert!((track.eased_progress(0.0) - 0.2).abs() < 0.00001);
        assert!((track.eased_progress(1.0) - 0.8).abs() < 0.00001);
    }

    #[test]
    fn position_waypoints_use_androidx_pixel_truncation() {
        use super::{MotionPathArc, MotionPositionKey, MotionPositionMode};
        use crate::Rect;
        let start = Rect { x: 1.0, y: 2.0, width: 11.0, height: 13.0 };
        let end = Rect { x: 102.0, y: 53.0, width: 20.0, height: 18.0 };
        let parent = Rect { x: 0.0, y: 0.0, width: 200.0, height: 100.0 };
        let key = MotionPositionKey { time: 0.5, mode: MotionPositionMode::Delta,
            arc: MotionPathArc::Unspecified, easing: None, x: Some(0.25), y: Some(0.3), width: None, height: None };
        let result = key.resolve(start, end, parent);
        assert_eq!((result.x, result.y, result.width, result.height), (25.0, 16.0, 15.0, 15.0));
        let result = MotionPositionKey { mode: MotionPositionMode::Path, ..key }.resolve(start, end, parent);
        assert!((result.x - 8.95).abs() < 0.0001 && (result.y - 45.65).abs() < 0.0001);
        let result = MotionPositionKey { mode: MotionPositionMode::Parent, ..key }.resolve(start, end, parent);
        assert_eq!((result.x, result.y, result.width, result.height), (46.0, 25.0, 15.0, 15.0));
    }

    #[test]
    fn state_variant_matches_negative_and_reversed_bounds() {
        let units = [MotionDimensionUnit::Dp; 4];
        let negative = MotionStateVariant { limits: [Some(-10.0), None, None, None] };
        let reversed = MotionStateVariant { limits: [Some(500.0), None, Some(300.0), None] };
        for width in [0.0, 300.0, 400.0, 500.0, 800.0] {
            assert!(negative.matches(width, 200.0, units, 1.0, 1.0));
            assert!(!reversed.matches(width, 200.0, units, 1.0, 1.0));
        }
    }

    #[test]
    fn threshold_trigger_allows_overshoot_and_missing_frame() {
        let trigger = MotionKeyTrigger { target: "child", receiver: "child", id: "trigger",
            threshold: 1.505, slack: 0.1, collision: None, post_layout: false,
            on_cross: "", on_positive: "", on_negative: "", view_transitions: [None; 3], custom: [&[]; 3] };
        let mut state = MotionTriggerState::default();
        assert_eq!(state.evaluate(trigger, 1.0), [false, false, false]);
        assert_eq!(state.evaluate(trigger, 1.7), [true, true, false]);
        let mut state = MotionTriggerState::default();
        let missing = MotionKeyTrigger { threshold: f32::NAN, ..trigger };
        for progress in [-2.0, 0.0, 2.0] {
            assert_eq!(state.evaluate(missing, progress), [false; 3]);
        }
    }

    #[test]
    fn threshold_trigger_extended_slack_matches_androidx_rearming() {
        let trigger = MotionKeyTrigger { target: "child", receiver: "child", id: "trigger",
            threshold: 0.5, slack: -0.25, collision: None, post_layout: true,
            on_cross: "", on_positive: "", on_negative: "", view_transitions: [None; 3], custom: [&[]; 3] };
        let mut state = MotionTriggerState::default();
        assert_eq!(state.evaluate(trigger, 0.6), [true, true, false]);
        assert_eq!(state.evaluate(trigger, 0.6), [false, false, false]);
        assert_eq!(state.evaluate(trigger, 0.4), [true, false, true]);
        let mut state = MotionTriggerState::default();
        let trigger = MotionKeyTrigger { slack: 1.5, ..trigger };
        assert_eq!(state.evaluate(trigger, 0.6), [true, true, false]);
        assert_eq!(state.evaluate(trigger, 1.0), [false, false, false]);
        assert_eq!(state.evaluate(trigger, 0.4), [false, false, true]);
        assert_eq!(state.evaluate(trigger, 0.6), [false, false, false]);
    }

    #[test]
    fn direct_view_transition_hit_rect_uses_android_integer_coordinates() {
        let parent = Rect { x: 10.0, y: 20.0, width: 300.0, height: 200.0 };
        let layout = Rect { x: 30.0, y: 40.0, width: 50.0, height: 40.0 };
        let translated = Rect { x: 30.6, y: 40.0, width: 50.0, height: 40.0 };
        assert!(motion_direct_hit_contains(translated, layout, parent, [79.9, 60.0]));
        assert!(!motion_direct_hit_contains(translated, layout, parent, [80.4, 60.0]));
        assert!(!motion_direct_hit_contains(translated, layout, parent, [29.9, 60.0]));
    }

    #[test]
    fn position_waypoint_center_rounding_matches_androidx() {
        let start = Rect { x: -3.308959, y: 0.0, width: 344.4784, height: 10.0 };
        let end = Rect { x: 783.3454, y: 0.0, width: 779.8955, height: 10.0 };
        let parent = Rect { x: 0.0, y: 0.0, width: 1200.0, height: 100.0 };
        let key = MotionPositionKey { time: 0.5, mode: MotionPositionMode::Delta,
            arc: MotionPathArc::Unspecified, easing: None, x: Some(0.72135377), y: None,
            width: Some(0.6577238), height: None };
        assert_eq!(key.resolve(start, end, parent).x, 578.0);
    }

    #[test]
    fn endpoint_position_keys_keep_unchanged_dimensions() {
        use super::{MotionPathArc, MotionPositionKey, MotionPositionMode, MotionPositionTrack};
        use crate::Rect;
        let start = Rect { x: 0.0, y: 0.0, width: 40.0, height: 30.0 };
        let end = Rect { x: 100.0, ..start };
        for time in [0.0, 1.0] {
            let key = MotionPositionKey { time, mode: MotionPositionMode::Delta,
                arc: MotionPathArc::Unspecified, easing: None, x: Some(0.2), y: None, width: None, height: None };
            for linear in [false, true] {
                let track = MotionPositionTrack { target: "child", start_easing: None, linear, keys: Box::leak(Box::new([key])) };
                for progress in [0.0, 0.5, 1.0] {
                    let result = track.sample(start, end, end, MotionPathArc::Unspecified, false, progress);
                    assert_eq!((result.width, result.height), (40.0, 30.0));
                }
            }
        }
        // A varying size is included in AndroidX's spline mask, but an
        // endpoint duplicate makes the monotonic spline NaN. setView then
        // retains the start size instead of collapsing it to zero.
        let key = MotionPositionKey { time: 0.0, mode: MotionPositionMode::Delta,
            arc: MotionPathArc::Unspecified, easing: None, x: None, y: None, width: None, height: None };
        let track = MotionPositionTrack { target: "child", start_easing: None, linear: false, keys: Box::leak(Box::new([key])) };
        let result = track.sample(start, Rect { width: 80.0, height: 60.0, ..end }, end, MotionPathArc::Unspecified, false, 0.5);
        assert_eq!((result.x, result.y, result.width, result.height), (0.0, 0.0, 40.0, 30.0));
    }

    #[test]
    fn endpoint_position_keys_match_pinned_curve_fit_samples() {
        use super::{sample_curve, MotionPathArc, MotionPositionKey, MotionPositionMode, MotionPositionTrack};
        use crate::Rect;
        let cases = [
            ([(0.0, 0.0), (0.0, 20.0), (1.0, 100.0)], [f32::NAN, 60.0, 100.0]),
            ([(0.0, 0.0), (1.0, 80.0), (1.0, 100.0)], [0.0, 40.0, 100.0]),
        ];
        for (points, expected) in cases {
            for (index, progress) in [0.0, 0.5, 1.0].into_iter().enumerate() {
                let spline = sample_curve(points.len(), |i| points[i], false, progress);
                assert!(spline.is_nan(), "spline at {progress}: {spline}");
                let linear = sample_curve(points.len(), |i| points[i], true, progress);
                assert!(if expected[index].is_nan() { linear.is_nan() }
                    else { (linear - expected[index]).abs() < 0.001 }, "linear at {progress}: {linear}");
            }
        }
        let start = Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };
        let end = Rect { x: 100.0, ..start };
        let parent = Rect { width: 100.0, height: 100.0, ..start };
        for (frame, x, expected) in [(0.0, 0.2, [f32::NAN, 60.0, 100.0]), (1.0, 0.8, [0.0, 40.0, 100.0])] {
            let key = MotionPositionKey { time: frame, mode: MotionPositionMode::Delta,
                arc: MotionPathArc::Unspecified, easing: None, x: Some(x), y: None, width: None, height: None };
            let track = MotionPositionTrack { target: "child", start_easing: None, linear: true, keys: Box::leak(Box::new([key])) };
            for (index, progress) in [0.0, 0.5, 1.0].into_iter().enumerate() {
                let value = track.sample(start, end, parent, MotionPathArc::Unspecified, false, progress).x;
                assert!(if expected[index].is_nan() { value == start.x } else { (value - expected[index]).abs() < 0.001 }, "frame {frame}, progress {progress}: {value}");
            }
        }
        let end = Rect { x: 100.0, y: 100.0, ..start };
        let arc_cases = [
            (MotionPathArc::None, 0.0, 0.2, [(f32::NAN, f32::NAN), (f32::NAN, f32::NAN), (60.0, 60.0), (100.0, 100.0), (116.0, 116.0)]),
            (MotionPathArc::None, 1.0, 0.8, [(-16.0, -16.0), (0.0, 0.0), (40.0, 40.0), (80.0, 80.0), (f32::NAN, f32::NAN)]),
            (MotionPathArc::StartVertical, 0.0, 0.2, [(f32::NAN, f32::NAN), (f32::NAN, f32::NAN), (43.431, 76.569), (100.0, 100.0), (125.132, 100.0)]),
            (MotionPathArc::StartVertical, 1.0, 0.8, [(0.0, -25.132), (0.0, 0.0), (23.431, 56.569), (80.0, 80.0), (f32::INFINITY, f32::NAN)]),
            (MotionPathArc::StartHorizontal, 0.0, 0.2, [(f32::NAN, f32::NAN), (f32::NAN, f32::NAN), (76.569, 43.431), (100.0, 100.0), (100.0, 125.132)]),
            (MotionPathArc::StartHorizontal, 1.0, 0.8, [(-25.132, 0.0), (0.0, 0.0), (56.569, 23.431), (80.0, 80.0), (f32::INFINITY, f32::INFINITY)]),
            (MotionPathArc::Flip, 0.0, 0.2, [(f32::NAN, f32::NAN), (f32::NAN, f32::NAN), (76.569, 43.431), (100.0, 100.0), (100.0, 125.132)]),
            (MotionPathArc::Flip, 1.0, 0.8, [(-25.132, 0.0), (0.0, 0.0), (56.569, 23.431), (80.0, 80.0), (f32::INFINITY, f32::INFINITY)]),
            (MotionPathArc::Below, 1.0, 0.8, [(0.0, -25.132), (0.0, 0.0), (23.431, 56.569), (80.0, 80.0), (f32::INFINITY, f32::NAN)]),
            (MotionPathArc::Above, 1.0, 0.8, [(-25.132, 0.0), (0.0, 0.0), (56.569, 23.431), (80.0, 80.0), (f32::INFINITY, f32::INFINITY)]),
        ];
        for (arc, frame, fraction, expected) in arc_cases {
            let key = MotionPositionKey { time: frame, mode: MotionPositionMode::Delta,
                arc: MotionPathArc::Unspecified, easing: None, x: Some(fraction), y: Some(fraction), width: None, height: None };
            let track = MotionPositionTrack { target: "child", start_easing: None, linear: false, keys: Box::leak(Box::new([key])) };
            for (index, progress) in [-0.2, 0.0, 0.5, 1.0, 1.2].into_iter().enumerate() {
                let result = track.sample(start, end, parent, arc, false, progress);
                for (value, wanted) in [(result.x, expected[index].0), (result.y, expected[index].1)] {
                    assert!(if wanted.is_nan() { value == 0.0 } else if wanted.is_infinite() { value == wanted } else { (value - wanted).abs() < 0.005 },
                        "arc frame {frame}, progress {progress}: {value} vs {wanted}");
                }
            }
        }
        let reversed_end = Rect { x: -100.0, y: -100.0, ..start };
        let negative_arc_cases = [
            (MotionPathArc::None, [(16.0, 16.0), (0.0, 0.0), (-40.0, -40.0), (-80.0, -80.0), (f32::NAN, f32::NAN)]),
            (MotionPathArc::StartVertical, [(0.0, 25.132), (0.0, 0.0), (-23.431, -56.569), (-80.0, -80.0), (f32::NEG_INFINITY, f32::NAN)]),
            (MotionPathArc::StartHorizontal, [(25.132, 0.0), (0.0, 0.0), (-56.569, -23.431), (-80.0, -80.0), (f32::NEG_INFINITY, f32::NEG_INFINITY)]),
            (MotionPathArc::Flip, [(25.132, 0.0), (0.0, 0.0), (-56.569, -23.431), (-80.0, -80.0), (f32::NEG_INFINITY, f32::NEG_INFINITY)]),
            (MotionPathArc::Below, [(25.132, 0.0), (0.0, 0.0), (-56.569, -23.431), (-80.0, -80.0), (f32::NEG_INFINITY, f32::NEG_INFINITY)]),
            (MotionPathArc::Above, [(0.0, 25.132), (0.0, 0.0), (-23.431, -56.569), (-80.0, -80.0), (f32::NEG_INFINITY, f32::NAN)]),
        ];
        for (arc, expected) in negative_arc_cases {
            let key = MotionPositionKey { time: 1.0, mode: MotionPositionMode::Delta,
                arc: MotionPathArc::Unspecified, easing: None, x: Some(0.8), y: Some(0.8), width: None, height: None };
            let track = MotionPositionTrack { target: "child", start_easing: None, linear: false, keys: Box::leak(Box::new([key])) };
            for (index, progress) in [-0.2, 0.0, 0.5, 1.0, 1.2].into_iter().enumerate() {
                let result = track.sample(start, reversed_end, parent, arc, false, progress);
                for (value, wanted) in [(result.x, expected[index].0), (result.y, expected[index].1)] {
                    assert!(if wanted.is_nan() { value == 0.0 } else if wanted.is_infinite() { value == wanted } else { (value - wanted).abs() < 0.005 },
                        "reversed arc progress {progress}: {value} vs {wanted}");
                }
            }
        }
    }
    use super::*;

    #[test]
    fn unknown_start_stagger_uses_androidx_signed_offsets() {
        let endpoints = [Rect { x: 0.0, y: 0.0, width: 10.0, height: 10.0 },
            Rect { x: 100.0, y: 0.0, width: 10.0, height: 10.0 }];
        for (stagger, input, expected) in [(-0.5, 0.0, [1.0/3.0,0.0]), (-0.5,0.5,[2.0/3.0,1.0/3.0]),
            (0.5,0.25,[0.0,0.5]), (0.5,1.0,[1.0,1.0])] {
            let mut values = [input; 2];
            stagger_unknown_start(stagger, &endpoints, &mut values);
            for i in 0..2 { assert!((values[i] - expected[i]).abs() < 0.0001, "stagger {stagger}, input {input}: {values:?}"); }
        }
    }

    #[test]
    fn spring_samples_match_androidx_core_probe_and_retain_velocity() {
        let config = MotionSpringConfig { mass: 1.0, stiffness: 100.0, damping: 5.0, threshold: 0.001,
            bounce_start: false, bounce_end: true };
        let mut spring = MotionSpring { config, position: 0.6, velocity: 0.0, started: 0.0, last_elapsed: 0.0 };
        for (time, position, velocity) in [(0.016,0.604975164,0.612440050), (0.033,0.620444298,1.194875717),
            (0.083,0.713787436,2.414828777), (0.166,0.938869715,2.713677168),
            (0.416,0.833922505,-3.553254843), (1.416,-369.343780518,-736.802185059)] {
            let (actual, stopped) = spring.advance(time, 1.0);
            assert!(!stopped && (actual-position).abs() < 0.0002 && (spring.velocity-velocity).abs() < 0.0005,
                "t {time}: {actual}, {}", spring.velocity);
        }
        let mut restarted = MotionSpring { config: MotionSpringConfig { bounce_start: true, bounce_end: false, ..config },
            position: 0.5, velocity: spring.velocity, started: 0.0, last_elapsed: 0.0 };
        for (time, position, velocity) in [(0.016,10.787478447,671.995910645), (0.083,44.132545471,307.776855469),
            (0.25,35.071956635,-312.514434814)] {
            let (actual, _) = restarted.advance(time, 0.0);
            assert!((actual-position).abs() < 0.0002 && (restarted.velocity-velocity).abs() < 0.0005,
                "restart t {time}: {actual}, {}", restarted.velocity);
        }
    }

    #[test]
    fn spring_snaps_retained_position_when_stop_threshold_is_reached() {
        let config = MotionSpringConfig { mass: 1.0, stiffness: 100.0, damping: 5.0, threshold: 0.001,
            bounce_start: false, bounce_end: false };
        let mut spring = MotionSpring { config, position: 0.9995, velocity: 0.0, started: 0.0, last_elapsed: 0.0 };
        assert_eq!(spring.advance(0.0, 1.0), (1.0, true));
        assert_eq!(spring.position, 1.0);
        assert_eq!(spring.advance(0.016, 1.0), (1.0, true));
    }

    #[test]
    fn completion_stop_state_matches_pinned_engine_for_fresh_and_reused_stages() {
        let release = MotionDeceleration { origin: 0.2, velocity: 0.2, acceleration: 1.0, started: 0.0 };
        let fresh = MotionCompletion::new(release, 0.8, 0.7, 2.0, 0.0);
        for time in [0.5, 0.6, 1.0, 2.0, 10.0] { assert!(!fresh.androidx_is_stopped(time)); }
        let previous = MotionCompletion::new(release, 0.8, 0.7, 0.3, fresh.stage3_end);
        assert!((previous.stage3_end - 0.6).abs() < 0.00001);
        let hard = MotionCompletion::new(MotionDeceleration { velocity: 2.0, ..release }, 0.8, 0.7, 2.0, previous.stage3_end);
        assert!(hard.androidx_is_stopped(0.6));
        assert!(!hard.androidx_is_stopped(1.0));
        assert!(!hard.androidx_is_stopped(2.0));
    }

    #[test]
    fn completion_over_speed_limit_matches_pinned_engine_stages() {
        let release = MotionDeceleration { origin: 0.0, velocity: 1.1, acceleration: 1.0, started: 0.0 };
        let profile = MotionCompletion::new(release, 0.7, 0.1, 0.5, 0.0);
        for (time, position, velocity) in [(0.0, -0.180000007, 0.5), (0.1, -0.129999995, 0.5),
            (0.5, 0.069999993, 0.5), (1.0, 0.319999993, 0.5), (2.0, 0.699949980, 0.010000229)] {
            assert!((profile.sample(time).0 - position).abs() < 0.00001, "time {time}");
            assert!((profile.androidx_velocity(time) - velocity).abs() < 0.00001, "time {time}");
            assert!(!profile.androidx_is_stopped(time));
        }
    }

    #[test]
    fn descendant_geometry_signature_tracks_held_display_progress() {
        let mut state = LayoutState::default();
        let playback = state.motion_playback.entry("scene").or_default();
        playback.progress = 0.8;
        playback.reported_target = Some(0.5);
        playback.retained_display_progress = Some(0.5);
        let first = state.motion_descendant_signature("scene", 1.0);
        state.motion_playback.get_mut("scene").unwrap().retained_display_progress = Some(0.75);
        let second = state.motion_descendant_signature("scene", 1.0);
        assert_ne!(first, second);
        state.motion_playback.get_mut("scene").unwrap().reported_target = None;
        let no_goal = state.motion_descendant_signature("scene", 1.0);
        state.motion_playback.get_mut("scene").unwrap().retained_display_progress = Some(0.25);
        assert_eq!(no_goal, state.motion_descendant_signature("scene", 1.0));
    }

    #[test]
    fn custom_splines_extrapolate_outside_their_key_range() {
        for linear in [false, true] {
            let track = MotionCustomTrack { target: "view", name: "value", start: None, end: None, linear,
                keys: &[(0.0, MotionCustomValue::Float(2.0)), (0.5, MotionCustomValue::Float(10.0)), (1.0, MotionCustomValue::Float(14.0))] };
            for (progress, expected) in [(-0.5, -6.0), (0.0, 2.0), (0.5, 10.0), (1.0, 14.0), (1.5, 18.0)] {
                let Some(MotionCustomValue::Float(value)) = track.sample(progress, 1.0, 1.0) else { panic!("missing custom value") };
                assert!((value - expected).abs() < 0.0001, "linear {linear}, progress {progress}, value {value}");
            }
            let endpoints = MotionCustomTrack { start: Some(MotionCustomValue::Float(2.0)), end: Some(MotionCustomValue::Float(10.0)), keys: &[], ..track };
            assert_eq!(endpoints.sample(-0.5, 1.0, 1.0), Some(MotionCustomValue::Float(-2.0)));
            assert_eq!(endpoints.sample(1.5, 1.0, 1.0), Some(MotionCustomValue::Float(14.0)));
        }
    }

    #[test]
    fn custom_color_and_dimension_extrapolation_matches_androidx_channels() {
        for drawable in [false, true] {
            let color = |rgba| if drawable { MotionCustomValue::ColorDrawable(rgba) } else { MotionCustomValue::Color(rgba) };
            let track = MotionCustomTrack { target: "view", name: "color", start: Some(color([16,64,200,64])),
                end: Some(color([240,192,50,192])), linear: true, keys: &[] };
            for (progress, expected) in [(-0.5, [0,0,238,0]), (0.5, [175,145,149,128]), (1.5, [255,227,0,255])] {
                assert_eq!(track.sample(progress, 1.0, 1.0), Some(color(expected)), "drawable {drawable}, progress {progress}");
                let keys = [(0.0, color([16,64,200,64])), (1.0, color([240,192,50,192]))];
                let keyed = MotionCustomTrack { start: None, end: None, ..track };
                assert_eq!(keyed.sample_with_keys(&keys, true, progress, 1.0, 1.0), Some(color(expected)),
                    "keyed drawable {drawable}, progress {progress}");
            }
        }
        let dimension = MotionCustomTrack { target: "view", name: "size", start: Some(MotionCustomValue::DimensionDp(10.0)),
            end: Some(MotionCustomValue::DimensionPx(60.0)), linear: true, keys: &[] };
        assert_eq!(dimension.sample(-0.5, 2.0, 1.0), Some(MotionCustomValue::DimensionDp(0.0)));
        assert_eq!(dimension.sample(1.5, 2.0, 1.0), Some(MotionCustomValue::DimensionDp(40.0)));
    }

    #[test]
    fn nonpositive_damping_spring_matches_androidx_and_remains_active() {
        for (damping, threshold, expected) in [(0.0, 0.0, [0.605109036, 0.621582747, 0.729923069, 1.033065319, 0.531685889]),
            (-1.0, -1.0, [0.605136395, 0.621821702, 0.733566225, 1.056960106, 0.466506064])] {
        let config = MotionSpringConfig { mass: 1.0, stiffness: 100.0, damping, threshold,
            bounce_start: false, bounce_end: false };
        let mut spring = MotionSpring { config, position: 0.6, velocity: 0.0, started: 0.0, last_elapsed: 0.0 };
        for (time, expected) in [0.016, 0.033, 0.083, 0.166, 0.416].into_iter().zip(expected) {
            let (position, stopped) = spring.advance(time, 1.0);
            assert!(!stopped && (position - expected).abs() < 0.00001, "damping {damping}, time {time}: {position}, stopped {stopped}");
        }
        }
    }

    #[test]
    fn spring_unset_stiffness_and_threshold_match_androidx() {
        for (stiffness, threshold, expected) in [(f64::NAN, f64::NAN, [0.6, 0.6, 0.6, 0.6, 0.6]),
            (100.0, f64::NAN, [0.604846597, 0.619394600, 0.700564504, 0.874597490, 1.008316278]),
            (f64::NAN, 0.001, [0.6, 0.6, 0.6, 0.6, 0.6])] {
            let config = MotionSpringConfig { mass: 1.0, stiffness, damping: 10.0, threshold,
                bounce_start: false, bounce_end: false };
            let mut spring = MotionSpring { config, position: 0.6, velocity: 0.0, started: 0.0, last_elapsed: 0.0 };
            for (time, expected) in [0.016, 0.033, 0.083, 0.166, 0.416].into_iter().zip(expected) {
                let (position, stopped) = spring.advance(time, 1.0);
                assert!(!stopped && (position - expected).abs() < 0.00001,
                    "stiffness {stiffness}, threshold {threshold}, time {time}: {position}, stopped {stopped}");
            }
        }
    }

    #[test]
    fn spring_release_uses_retained_integrator_velocity() {
        let config = MotionSpringConfig { mass: 1.0, stiffness: 100.0, damping: 5.0, threshold: 0.001,
            bounce_start: false, bounce_end: true };
        let swipe = MotionSwipe { direction: MotionSwipeDirection::Right, threshold: 0.0, drag_scale: 1.0,
            max_acceleration: 2.0, max_velocity: 4.0, nested_scroll_flags: 0, move_when_scroll_at_top: false,
            spring: Some(config), anchor: None, rotation_center: None, side: MotionSwipeSide::Middle,
            region: None, bounds: None, release: MotionSwipeRelease::End };
        for release_velocity in [-1.0, 0.0, 1.0] {
            let mut state = LayoutState::default();
            state.motion_playback.entry("scene").or_default().spring_velocity = 0.75;
            state.release_motion_swipe("scene", swipe, 0.6, release_velocity, 0.0, true);
            let Some(MotionReleaseProfile::Spring(spring)) = state.motion_playback["scene"].release_profile else { panic!("expected spring") };
            assert_eq!(spring.velocity, 0.75);
        }
    }

    #[test]
    fn cycle_waveforms_match_androidx_nonzero_phase_probe() {
        // Expected values from the pinned AndroidX Oscillator.getValue with
        // getP(time) = 0.25 and phase = 0.125.
        for (wave, expected) in [(MotionWave::Sin, 0.70710677), (MotionWave::Square, 1.0),
            (MotionWave::Triangle, 0.5), (MotionWave::Sawtooth, 0.75),
            (MotionWave::ReverseSawtooth, -0.75), (MotionWave::Cos, -1.0), (MotionWave::Bounce, 0.75)] {
            assert!((wave.sample(0.125, 0.25) - expected).abs() < 0.00001);
        }
    }

    #[test]
    fn rotational_swipe_release_projects_three_times_angular_velocity() {
        let swipe = MotionSwipe { direction: MotionSwipeDirection::Clockwise, threshold: 0.0,
            drag_scale: 1.0, max_acceleration: 2.0, max_velocity: 4.0, nested_scroll_flags: 0,
            move_when_scroll_at_top: false, spring: None, anchor: None, rotation_center: None,
            side: MotionSwipeSide::Middle, region: None, bounds: None, release: MotionSwipeRelease::Auto };
        let mut state = LayoutState::default();
        state.release_motion_swipe("scene", swipe, 0.4, 0.05, 0.0, true);
        let playback = &state.motion_playback["scene"];
        assert_eq!(playback.target, Some(1.0));
        let Some(MotionReleaseProfile::Complete(profile)) = playback.release_profile else { panic!("expected completion profile") };
        assert!((profile.velocities[0] - 0.15).abs() < 0.0001);
        let mut state = LayoutState::default();
        state.release_motion_swipe("scene", swipe, 0.25, 0.25, 0.0, true);
        assert!(state.motion_playback.get("scene").is_none());
    }

    #[test]
    fn linear_swipe_release_at_endpoint_follows_projected_target() {
        let swipe = MotionSwipe { direction: MotionSwipeDirection::Right, threshold: 0.0,
            drag_scale: 1.0, max_acceleration: 2.0, max_velocity: 4.0, nested_scroll_flags: 0,
            move_when_scroll_at_top: false, spring: None, anchor: None, rotation_center: None,
            side: MotionSwipeSide::Middle, region: None, bounds: None, release: MotionSwipeRelease::Auto };
        for (progress, velocity, expected) in [(0.0, 2.0, Some(1.0)), (1.0, -2.0, Some(0.0))] {
            let mut state = LayoutState::default();
            state.release_motion_swipe("scene", swipe, progress, velocity, 0.0, true);
            assert_eq!(state.motion_playback.get("scene").and_then(|playback| playback.target), expected);
        }
        for (progress, velocity, release) in [(0.0, 0.3, MotionSwipeRelease::End), (1.0, -0.3, MotionSwipeRelease::Start)] {
            let mut state = LayoutState::default();
            state.release_motion_swipe("scene", MotionSwipe { release, ..swipe }, progress, velocity, 0.0, true);
            assert!(state.motion_playback.get("scene").is_none());
        }
        for (touch, expected_sign) in [(true, 1.0), (false, -1.0)] {
            let mut state = LayoutState::default();
            state.release_motion_swipe("scene", MotionSwipe { release: MotionSwipeRelease::NeverToStart, ..swipe }, 0.2, -1.0, 0.0, touch);
            let Some(MotionReleaseProfile::Complete(profile)) = state.motion_playback["scene"].release_profile else { panic!("expected completion profile") };
            assert_eq!(profile.velocities[0].signum(), expected_sign);
        }
    }

    #[test]
    fn decelerating_swipe_retains_projected_goal_for_touch_and_nested_scroll() {
        let swipe = MotionSwipe { direction: MotionSwipeDirection::Right, threshold: 0.0,
            drag_scale: 1.0, max_acceleration: 2.0, max_velocity: 4.0, nested_scroll_flags: 0,
            move_when_scroll_at_top: false, spring: None, anchor: None, rotation_center: None,
            side: MotionSwipeSide::Middle, region: None, bounds: None, release: MotionSwipeRelease::Decelerate };
        for touch in [false, true] {
            for (progress, velocity, goal) in [(0.2, 0.2, 0.0), (0.8, -0.2, 1.0)] {
                let mut state = LayoutState::default();
                state.release_motion_swipe("scene", swipe, progress, velocity, 0.0, touch);
                let playback = &state.motion_playback["scene"];
                assert_eq!(playback.reported_target, Some(goal));
                assert!((playback.target.unwrap() - (progress + velocity * velocity.abs() / 4.0)).abs() < 0.00001);
            }
        }
    }

    #[test]
    fn linear_cycle_curve_uses_androidx_double_interpolation_order() {
        let points = [(0.17, 23_330_008.0), (0.83, -91_820_848.0)];
        let value = sample_custom_curve_double(points.len(), |i| points[i], true, 0.42015293);
        assert_eq!(value, -20_314_422.753636688);
    }

    #[test]
    fn cycle_curve_duplicate_endpoints_match_androidx() {
        for (middle, linear_expected) in [(0.0, [f32::NEG_INFINITY, f32::NAN, 12.0, 14.0, 16.0]),
            (1.0, [-2.0, 2.0, 6.0, 14.0, 18.0])] {
            let points = [(0.0, 2.0), (middle, 10.0), (1.0, 14.0)];
            for (progress, expected) in [-0.5, 0.0, 0.5, 1.0, 1.5].into_iter().zip(linear_expected) {
                let linear = sample_custom_curve(points.len(), |i| points[i], true, progress);
                let spline = sample_custom_curve(points.len(), |i| points[i], false, progress);
                assert!(linear == expected || linear.is_nan() && expected.is_nan(), "middle {middle}, progress {progress}, linear {linear}, expected {expected}");
                assert!(spline.is_nan(), "middle {middle}, progress {progress}, spline {spline}");
            }
        }
    }

    #[test]
    fn progress_cycle_always_uses_spline_curve_fit() {
        for linear in [false, true] {
            let track = MotionCycleTrack { target: "child", property: MotionProperty::Custom("value"), wave: MotionWave::Sin, linear,
                keys: &[
                    MotionCycleKey { progress: 0.0, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.0, phase: 0.0 },
                    MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(10.0), period: 1.0, offset: 0.0, phase: 0.0 },
                    MotionCycleKey { progress: 1.0, amplitude: MotionCustomValue::Float(10.0), period: 1.0, offset: 0.0, phase: 0.0 },
                ] };
            for (progress, expected) in [(0.25, -6.25), (0.75, 10.0)] {
                let actual = track.sample(progress, 1.0, 1.0);
                assert!((actual - expected).abs() < 0.0001, "linear {linear}, progress {progress}: {actual}");
            }
        }
    }

    #[test]
    fn cycle_envelopes_keep_double_precision_until_final_value() {
        let track = MotionCycleTrack { target: "child", property: MotionProperty::Custom("value"), wave: MotionWave::Sin, linear: false,
            keys: &[
                MotionCycleKey { progress: 0.1, amplitude: MotionCustomValue::Float(1_000_000.0), period: 4.0, offset: 0.1, phase: 0.12345679 },
                MotionCycleKey { progress: 0.9, amplitude: MotionCustomValue::Float(1_500_000.0), period: 8.0, offset: 0.3, phase: 0.9876543 },
            ] };
        for (progress, expected) in [(0.15, -554691.6875), (0.31, 1092395.125), (0.47, -884548.0625), (0.83, 1396315.75)] {
            let actual = track.sample(progress, 1.0, 1.0);
            assert!((actual - expected).abs() <= 0.125, "progress {progress}: {actual}, expected {expected}");
        }
    }

    #[test]
    fn cycle_envelopes_extrapolate_before_and_after_authored_keys() {
        for linear in [false, true] {
            let keys = &[
                MotionCycleKey { progress: 0.25, amplitude: MotionCustomValue::Float(2.0), period: 1.0, offset: 3.0, phase: 0.0 },
                MotionCycleKey { progress: 0.75, amplitude: MotionCustomValue::Float(6.0), period: 1.0, offset: 5.0, phase: 0.0 },
            ];
            let track = MotionCycleTrack { target: "child", property: MotionProperty::Custom("value"), wave: MotionWave::Sin, linear, keys };
            for (progress, amplitude, offset) in [(0.0, 0.0, 2.0), (0.25, 2.0, 3.0), (0.75, 6.0, 5.0), (1.0, 8.0, 6.0)] {
                assert_eq!(track.envelope_with_keys(keys, linear, progress, |key| key.amplitude.channels()[0]), amplitude);
                assert_eq!(track.offset_envelope_with_keys(keys, None, linear, progress, 1.0, 1.0), offset);
            }
        }
    }

    #[test]
    fn cycle_offset_units_resolve_for_spatial_and_custom_properties() {
        let keys = &[
            MotionCycleKey { progress: 0.0, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 6.0, phase: 0.0 },
            MotionCycleKey { progress: 0.3, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 6.0, phase: 0.0 },
            MotionCycleKey { progress: 0.6, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 6.0, phase: 0.0 },
            MotionCycleKey { progress: 1.0, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 6.0, phase: 0.0 },
        ];
        let track = MotionCycleTrack { target: "child", property: MotionProperty::TranslationX,
            wave: MotionWave::WithOffsetUnits(&MotionWave::Sin, &[MotionOffsetUnit::Number, MotionOffsetUnit::Px, MotionOffsetUnit::Dp, MotionOffsetUnit::Sp]), linear: true, keys };
        for (progress, expected) in [(0.0, 3.0), (0.3, 3.0), (0.6, 6.0), (1.0, 9.0)] {
            assert!((track.offset_envelope(progress, 2.0, 1.5) - expected).abs() < 0.001);
            let custom = MotionCycleTrack { property: MotionProperty::Custom("value"), ..track };
            assert!((custom.offset_envelope(progress, 2.0, 1.5) - expected * 2.0).abs() < 0.001);
        }
    }

    #[test]
    fn cycle_spatial_amplitudes_convert_before_interpolation() {
        let track = MotionCycleTrack { target: "child", property: MotionProperty::TranslationX,
            wave: MotionWave::WithOffsetUnits(&MotionWave::Sin, &[MotionOffsetUnit::Px, MotionOffsetUnit::Dp]), linear: true,
            keys: &[
                MotionCycleKey { progress: 0.25, amplitude: MotionCustomValue::DimensionPx(4.0), period: 1.0, offset: 2.0, phase: 0.0 },
                MotionCycleKey { progress: 0.75, amplitude: MotionCustomValue::DimensionSp(4.0), period: 1.0, offset: 2.0, phase: 0.0 },
            ] };
        let equivalent = MotionCycleTrack { wave: MotionWave::Sin, keys: &[
            MotionCycleKey { progress: 0.25, amplitude: MotionCustomValue::Float(2.0), period: 1.0, offset: 1.0, phase: 0.0 },
            MotionCycleKey { progress: 0.75, amplitude: MotionCustomValue::Float(6.0), period: 1.0, offset: 2.0, phase: 0.0 },
        ], ..track };
        for progress in [0.1, 0.25, 0.5, 0.75, 0.9] {
            assert!((track.sample(progress, 2.0, 1.5) - equivalent.sample(progress, 2.0, 1.5)).abs() < 0.0001);
        }
    }

    #[test]
    fn quantizer_linear_resource_differs_from_linear_enum() {
        let quantizer = MotionQuantizer { target: "child", steps: 4, phase: 0.0, easing: None };
        // AndroidX maps the linear enum to null, but loads a linear resource as an interpolator.
        assert_eq!(quantizer.sample(0.0625), 0.0);
        assert_eq!(MotionQuantizer { easing: Some(MotionEasing::Linear), ..quantizer }.sample(0.0625), 0.0625);
        assert_eq!(MotionQuantizer { easing: Some(MotionEasing::AccelerateFactor(1.0)), ..quantizer }.sample(0.0625), 0.015625);
    }

    #[test]
    fn quantizer_phase_is_sampled_at_both_endpoints() {
        let quantizer = MotionQuantizer { target: "child", steps: 4, phase: 0.5, easing: Some(MotionEasing::Linear) };
        assert_eq!(quantizer.sample(0.0), 0.125);
        assert_eq!(quantizer.sample(1.0), 1.125);
        assert_eq!(MotionQuantizer { easing: None, phase: 0.75, ..quantizer }.sample(0.0), 0.25);
        assert_eq!(MotionQuantizer { easing: None, phase: 0.75, ..quantizer }.sample(1.0), 1.25);
    }

    #[test]
    fn quantizer_evaluates_negative_phase_using_the_selected_interpolator() {
        let quantizer = MotionQuantizer {
            target: "child",
            steps: 4,
            phase: -0.5,
            easing: Some(MotionEasing::EaseIn),
        };
        assert_eq!(quantizer.sample(0.0625), 0.015625);
        assert_eq!(
            MotionQuantizer { easing: None, ..quantizer }.sample(0.0625),
            0.0,
        );
        assert_eq!(
            MotionQuantizer {
                easing: Some(MotionEasing::Cubic([0.4, 0.0, 0.2, 1.0])),
                ..quantizer
            }.sample(0.0625),
            0.0,
        );
    }

    #[test]
    fn quantizer_applies_spline_endpoint_instead_of_forcing_zero() {
        let quantizer = MotionQuantizer {
            target: "child", steps: 4, phase: 0.0,
            easing: Some(MotionEasing::Spline(&[0.2, 0.8])),
        };
        assert!((quantizer.sample(0.0) - 0.05).abs() < 0.00001);
        assert!((quantizer.sample(0.25) - 0.30).abs() < 0.00001);
        assert!((quantizer.sample(1.0) - 1.05).abs() < 0.00001);
    }

    #[test]
    fn path_tangent_sampling_follows_the_extrapolated_arc() {
        let start = Rect { x: 0.0, y: 0.0, width: 10.0, height: 10.0 };
        let end = Rect { x: 80.0, y: 120.0, ..start };
        let arc = MotionPathArc::StartVertical;
        let progress = MotionEasing::Overshoot.sample(0.7);
        let [before, after] = motion_sample_span(progress, 0.001);
        assert!(before > 1.0 && before < progress && after > progress);
        let (x0, y0) = arc.position(start, end, before);
        let (x1, y1) = arc.position(start, end, after);
        assert!(x1 > x0);
        assert_eq!(y1, y0);

        let progress = MotionEasing::Anticipate.sample(0.3);
        let [before, after] = motion_sample_span(progress, 0.001);
        assert!(before < progress && progress < after && after < 0.0);
        let (x0, y0) = arc.position(start, end, before);
        let (x1, y1) = arc.position(start, end, after);
        assert_eq!(x1, x0);
        assert!(y1 > y0);
    }

    #[test]
    fn keyed_path_extrapolates_the_outgoing_arc_and_size() {
        let start = Rect { x: 0.0, y: 0.0, width: 10.0, height: 10.0 };
        let end = Rect { x: 80.0, y: 120.0, width: 30.0, height: 20.0 };
        let track = MotionPositionTrack {
            target: "child",
            start_easing: None,
            linear: false,
            keys: &[MotionPositionKey {
                time: 0.5,
                mode: MotionPositionMode::Delta,
                arc: MotionPathArc::StartHorizontal,
                easing: None,
                x: None,
                y: None,
                width: None,
                height: None,
            }],
        };
        let progress = MotionEasing::Overshoot.sample(0.7);
        let sample = track.sample(start, end, end, MotionPathArc::StartVertical, false, progress);
        assert!((sample.x - end.x).abs() < 0.001);
        assert!(sample.y > end.y);
        assert!(sample.width > end.width && sample.height > end.height);
    }

    #[test]
    fn path_interpolator_samples_by_x_with_vertical_segments() {
        let path = MotionEasing::Path(&[(0.0, 0.0), (0.5, 0.2), (0.5, 0.8), (1.0, 1.0)]);
        for (x, y) in [(0.0, 0.0), (0.25, 0.1), (0.5, 0.8), (0.75, 0.9), (1.0, 1.0)] {
            assert!((path.sample(x) - y).abs() < 0.0001);
        }
    }

    #[test]
    fn release_profiles_preserve_reverse_velocity_and_cruise_limit() {
        let reverse = MotionDeceleration {
            origin: 0.5,
            velocity: -0.2,
            acceleration: 1.0,
            started: 0.0,
        };
        let completion = MotionCompletion::new(reverse, 1.0, 0.7, 2.0, 0.0);
        assert!((completion.sample(0.2).0 - 0.48).abs() < 0.0001);
        assert!((completion.sample(5.0).0 - 1.0).abs() < 0.0001);
        let resting = MotionDeceleration {
            origin: 0.0,
            velocity: 0.0,
            ..reverse
        };
        let limited = MotionCompletion::new(resting, 1.0, 0.7, 0.2, 0.0);
        let (before, done) = limited.sample(1.0);
        assert!(!done);
        assert!((limited.sample(2.0).0 - before - 0.2).abs() < 0.0001);
        assert!(limited.sample(6.0).1);
        assert!((limited.sample(6.0).0 - 1.0).abs() < 0.0001);
    }

    #[test]
    fn quantization_holds_steps_and_applies_phase_and_easing() {
        let snap = MotionQuantizer {
            target: "marker",
            steps: 4,
            phase: 0.0,
            easing: None,
        };
        assert_eq!(snap.sample(0.125), 0.0);
        assert_eq!(snap.sample(0.4), 0.5);
        assert_eq!(snap.sample(0.48), 0.5);
        assert_eq!(snap.sample(0.66), 0.75);
        let phased = MotionQuantizer {
            phase: 0.25,
            ..snap
        };
        assert_eq!(phased.sample(0.1), 0.25);
        let eased = MotionQuantizer {
            easing: Some(MotionEasing::EaseIn),
            ..snap
        };
        assert!((eased.sample(0.1) - 0.04).abs() < 0.000001);
    }

    #[test]
    fn spline_matches_androidx_step_curve() {
        let curve = MotionEasing::Spline(&[0.0, 0.2, 0.2, 1.0]);
        for (t, expected) in [
            (0.125, 0.10234375),
            (0.25, 0.18125),
            (0.5, 0.2),
            (0.75, 0.3015625),
            (0.875, 0.6736328),
        ] {
            assert!((curve.sample(t) - expected).abs() < 0.000001);
        }
    }

    #[test]
    fn schlick_matches_both_androidx_branches() {
        let curve = MotionEasing::Schlick(2.0, 0.8);
        for (t, value) in [
            (0.25, 0.14814815),
            (0.5, 0.36363636),
            (0.8, -0.2),
            (0.9, -0.06666667),
        ] {
            assert!((curve.sample(t) - value).abs() < 0.000001);
        }
        assert_eq!(curve.sample(0.0), 0.0);
        assert_eq!(curve.sample(1.0), 1.0);
        // AndroidX parses these finite parameters without restricting the
        // shape or threshold to the conventional easing range.
        assert_eq!(MotionEasing::Schlick(-1.0, 2.0).sample_curve(0.5), -1.0);
        assert_eq!(MotionEasing::Schlick(0.0, -0.5).sample_curve(0.5), -1.5);
    }

    #[test]
    fn alpha_keyframe_curves_match_androidx_reference() {
        let keys = &[(0.5, 0.9), (0.75, 0.2)];
        for (linear, expected) in [
            (false, [0.59375, 0.9, 0.528125, 0.2, 0.50625]),
            (true, [0.45, 0.9, 0.55, 0.2, 0.6]),
        ] {
            let track = MotionPropertyTrack {
                target: "caption",
                property: MotionProperty::Alpha,
                linear,
                keys,
            };
            for (progress, alpha) in [0.25, 0.5, 0.625, 0.75, 0.875].into_iter().zip(expected) {
                assert!((track.sample(0.0, 1.0, progress) - alpha).abs() < 0.00001);
            }
        }
    }

    #[test]
    fn scene_arc_midpoints_match_androidx_reference() {
        let start = Rect {
            x: 16.0,
            y: 12.0,
            width: 116.0,
            height: 52.0,
        };
        let end = Rect {
            x: 148.0,
            y: 98.0,
            width: 184.0,
            height: 72.0,
        };
        for (mode, expected_x, expected_y) in [
            (MotionPathArc::None, 82.0, 55.0),
            (MotionPathArc::StartVertical, 64.49306, 78.60318),
            (MotionPathArc::StartHorizontal, 99.50694, 31.39682),
            (MotionPathArc::Flip, 99.50694, 31.39682),
            (MotionPathArc::Below, 64.49306, 78.60318),
            (MotionPathArc::Above, 99.50694, 31.39682),
        ] {
            let (x, y) = mode.position(start, end, 0.5);
            assert!((x - expected_x).abs() < 0.02, "{x} != {expected_x}");
            assert!((y - expected_y).abs() < 0.02, "{y} != {expected_y}");
        }

        let vertical_end = Rect { x: start.x, ..end };
        assert_eq!(
            MotionPathArc::Above.position(start, vertical_end, 0.5),
            (16.0, 55.0)
        );
    }
}
