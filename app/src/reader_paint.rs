//! Update existing paint properties without evaluating Splash or recompiling shaders.
//! These value-only packets use the same apply path as Animator snapshots. They
//! must not add shader fields, replace templates, or change layout/font styles.
use makepad_widgets::*;

fn set_path(vm: &mut ScriptVm, root: ScriptObject, path: &[LiveId], value: ScriptValue) {
    let Some((&last, parents)) = path.split_last() else {
        return;
    };
    let mut parent = root;
    for &key in parents {
        let existing = vm.bx.heap.value(parent, key.into(), NoTrap);
        parent = if let Some(child) = existing.as_object() {
            child
        } else {
            let child = vm.bx.heap.new_object();
            vm.bx.heap.set_value_def(parent, key.into(), child.into());
            child
        };
    }
    vm.bx.heap.set_value_def(parent, last.into(), value);
}

pub fn apply_widget_paint(
    cx: &mut Cx,
    mut widget: WidgetRef,
    colors: &[(&[LiveId], Vec4f)],
    numbers: &[(&[LiveId], f64)],
) {
    if widget.is_empty() {
        return;
    }
    cx.with_vm(|vm| {
        let root = vm.bx.heap.new_object();
        for &(path, color) in colors {
            let value = color.script_to_value(vm);
            set_path(vm, root, path, value);
        }
        for &(path, number) in numbers {
            set_path(vm, root, path, number.into());
        }
        widget.script_apply(vm, &Apply::Animate, &mut Scope::empty(), root.into());
    });
}

fn set_path_preserving_proto(
    vm: &mut ScriptVm,
    root: ScriptObject,
    source: ScriptObject,
    path: &[LiveId],
    value: ScriptValue,
) {
    let Some((&last, parents)) = path.split_last() else {
        return;
    };
    let mut parent = root;
    let mut proto_parent = source;
    for &key in parents {
        let proto_child = if proto_parent != ScriptObject::ZERO {
            vm.bx
                .heap
                .value(proto_parent, key.into(), NoTrap)
                .as_object()
                .unwrap_or(ScriptObject::ZERO)
        } else {
            ScriptObject::ZERO
        };
        let existing = vm.bx.heap.value(parent, key.into(), NoTrap);
        parent = if let Some(child) = existing.as_object() {
            child
        } else {
            let child = if proto_child != ScriptObject::ZERO {
                vm.bx.heap.new_with_proto(proto_child.into())
            } else {
                vm.bx.heap.new_object()
            };
            vm.bx.heap.set_value_def(parent, key.into(), child.into());
            child
        };
        proto_parent = proto_child;
    }
    vm.bx.heap.set_value_def(parent, last.into(), value);
}

/// Updates a `ScrollYView`'s vertical scrollbar handle colors at runtime.
/// `View::on_after_apply` only forwards `scroll_bars` updates to `scroll_bars_obj`
/// when `apply.is_reload()` is true; cloning each level from `widget.script_source()`
/// preserves the scrollbar's shader/layout prototype chain while `Apply::ScriptReapply`
/// leaves `View`'s children untouched.
pub fn apply_scroll_view_bar_palette(
    cx: &mut Cx,
    mut widget: WidgetRef,
    color: Vec4f,
    color_hover: Vec4f,
    color_drag: Vec4f,
) {
    if widget.is_empty() {
        return;
    }
    let source = widget.script_source();
    if source == ScriptObject::ZERO {
        return;
    }
    let saved_view_layout = widget
        .as_view()
        .borrow()
        .map(|view| (view.walk, view.layout));
    cx.with_vm(|vm| {
        let root = vm.bx.heap.new_object();
        for (path, c) in [
            (ids!(scroll_bars.scroll_bar_y.draw_bg.color), color),
            (
                ids!(scroll_bars.scroll_bar_y.draw_bg.color_hover),
                color_hover,
            ),
            (
                ids!(scroll_bars.scroll_bar_y.draw_bg.color_drag),
                color_drag,
            ),
        ] {
            let value = c.script_to_value(vm);
            set_path_preserving_proto(vm, root, source, path, value);
        }
        widget.script_apply(vm, &Apply::ScriptReapply, &mut Scope::empty(), root.into());
    });
    if let Some((walk, layout)) = saved_view_layout {
        if let Some(mut view) = widget.as_view().borrow_mut() {
            view.walk = walk;
            view.layout = layout;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Script, ScriptHook)]
    struct Probe {
        #[live]
        color: Vec4f,
        #[live]
        ring: f64,
        #[live]
        width: f64,
        #[source]
        source: ScriptObjectRef,
    }

    #[test]
    fn paint_packets_share_nested_objects_and_preserve_unmentioned_layout_and_source() {
        let mut owner =
            makepad_widgets::makepad_platform::makepad_script::ScriptVmHost::new((), ());
        let mut vm = ScriptVm {
            host: owner.host_context(),
            bx: Box::new(ScriptVmBase::new()),
        };
        let source = vm.bx.heap.new_object();
        let mut probe = Probe {
            color: Vec4f::default(),
            ring: 0.0,
            width: 44.0,
            source: vm.bx.heap.new_object_ref(source),
        };
        let root = vm.bx.heap.new_object();
        let color = Vec4f::from_u32(0xdf8267ff);
        let value = color.script_to_value(&mut vm);
        set_path(&mut vm, root, ids!(draw_bg.color), value);
        set_path(&mut vm, root, ids!(draw_bg.ring), 1.4.into());
        let child = vm.bx.heap.value(root, id!(draw_bg).into(), NoTrap);
        probe.script_apply(&mut vm, &Apply::Animate, &mut Scope::empty(), child);
        assert_eq!(probe.color, color);
        assert_eq!(probe.ring, 1.4);
        assert_eq!(probe.width, 44.0);
        assert_eq!(probe.source.as_object(), source);
    }
}
