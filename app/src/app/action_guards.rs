//! Passive-batch & fast-path action guards.
//!
//! Prevents pure scroll / save-ack / boundary-turn batches from running
//! global widget-tree lookups while never skipping clicks or data actions.

use super::*;

/// Passive widget notifications still reach widgets, but require no global
/// control lookup. Never skip a mixed batch containing a click or data action.
pub(in crate::app) fn app_action_batch_is_passive(actions: &Actions, on_reader_page: bool) -> bool {
    actions.iter().all(|action| {
        let Some(widget) = action.as_widget_action() else {
            return false;
        };
        matches!(
            widget.action.downcast_ref::<ShelfListAction>(),
            Some(ShelfListAction::Scroll)
        ) || (!on_reader_page
            && matches!(
                widget.action.downcast_ref::<PortalListAction>(),
                Some(PortalListAction::Scroll)
            ))
            || matches!(
                widget.action.downcast_ref::<ViewAction>(),
                Some(
                    ViewAction::FingerDown(_)
                        | ViewAction::FingerMove(_)
                        | ViewAction::FingerHoverIn(_)
                        | ViewAction::FingerHoverOut(_)
                )
            )
            || matches!(
                widget.action.downcast_ref::<ButtonAction>(),
                Some(ButtonAction::Pressed(_) | ButtonAction::Released(_))
            )
    })
}

/// Preserve progress handling for reader scrolling without searching every
/// unrelated button. A click or data notice in the same batch still runs fully.
pub(in crate::app) fn reader_scroll_notices_only(actions: &Actions) -> bool {
    app_action_batch_is_passive(actions, false)
        && actions.iter().any(|action| {
            action.as_widget_action().is_some_and(|widget| {
                matches!(
                    widget.action.downcast_ref::<PortalListAction>(),
                    Some(PortalListAction::Scroll)
                )
            })
        })
}

/// Typed worker notices are fully handled before the control-routing section.
/// A mixed click/data batch still needs that section; a pure data batch does not.
pub(in crate::app) fn app_actions_have_widgets(actions: &Actions) -> bool {
    actions
        .iter()
        .any(|action| action.as_widget_action().is_some())
}

pub(in crate::app) fn reader_boundary_notices_only(actions: &Actions) -> bool {
    !actions.is_empty()
        && actions
            .iter()
            .all(|action| action.downcast_ref::<ScrollBoundaryTurn>().is_some())
}

pub(in crate::app) fn reader_settings_notices_only(actions: &Actions) -> bool {
    !actions.is_empty()
        && actions
            .iter()
            .all(|action| action.downcast_ref::<ReaderSettingsAction>().is_some())
}

#[cfg(test)]
mod passive_action_tests {
    use super::*;

    fn widget_action(value: impl WidgetActionTrait) -> Action {
        Box::new(WidgetAction {
            data: None,
            action: Box::new(value),
            widget_uid: WidgetUid(1),
            group: None,
        })
    }

    #[test]
    fn typed_notice_routing_preserves_mixed_clicks_and_handles_data_before_the_guard() {
        let mut actions: Vec<Action> = vec![Box::new(ReaderAction::OpenError {
            request_id: 1,
            error: "missing".into(),
        })];
        assert!(!app_actions_have_widgets(&actions));
        actions.push(widget_action(ButtonAction::Clicked(Default::default())));
        assert!(app_actions_have_widgets(&actions));
        assert!(!app_actions_have_widgets(&[]));
        let source = include_str!("controllers/actions.rs");
        let handler = source
            .rsplit_once("    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions)")
            .unwrap()
            .1;
        let guard = handler
            .find("if !app_actions_have_widgets(actions)")
            .unwrap();
        for typed in [
            "action.downcast_ref::<ReaderAction>()",
            "action.downcast_ref::<crate::reader_math::Ready>()",
            "action.downcast_ref::<ShelfAction>()",
            "action.downcast_ref::<ReaderPaginationAction>()",
            "action.downcast_ref::<NoteAction>()",
        ] {
            assert!(handler.find(typed).unwrap() < guard);
        }
        assert!(guard < handler.find("controls.begin_projection(&self.ui)").unwrap());
    }

    #[test]
    fn save_notice_shortcut_keeps_errors_and_rejects_mixed_clicks() {
        let mut actions: Vec<Action> = vec![
            Box::new(ReaderSettingsAction::Saved),
            Box::new(ReaderSettingsAction::Error("disk".to_string())),
        ];
        assert!(reader_settings_notices_only(&actions));
        actions.push(widget_action(ButtonAction::Clicked(Default::default())));
        assert!(!reader_settings_notices_only(&actions));
        assert!(!reader_settings_notices_only(&vec![]));
    }

    #[test]
    fn scroll_only_batches_skip_global_lookups_but_reader_progress_does_not() {
        assert!(app_action_batch_is_passive(
            &vec![widget_action(ShelfListAction::Scroll)],
            false
        ));
        let actions = vec![widget_action(PortalListAction::Scroll)];
        assert!(app_action_batch_is_passive(&actions, false));
        assert!(!app_action_batch_is_passive(&actions, true));
        assert!(reader_scroll_notices_only(&actions));
        let mut mixed = actions;
        mixed.push(widget_action(ButtonAction::Clicked(Default::default())));
        assert!(!reader_scroll_notices_only(&mixed));
        let notices: Vec<Action> = vec![Box::new(ReaderSettingsAction::Saved)];
        assert!(!reader_scroll_notices_only(&notices));
    }

    #[test]
    fn boundary_shortcut_preserves_mixed_clicks_and_data_actions() {
        let boundary = || {
            Box::new(ScrollBoundaryTurn {
                chapter: 0,
                content_version: 1,
                forward: true,
            }) as Action
        };
        assert!(reader_boundary_notices_only(&vec![boundary(), boundary()]));
        assert!(!reader_boundary_notices_only(&vec![]));
        assert!(!reader_boundary_notices_only(&vec![
            boundary(),
            widget_action(ButtonAction::Clicked(Default::default()))
        ]));
        assert!(!reader_boundary_notices_only(&vec![
            boundary(),
            Box::new(ReaderSettingsAction::Saved)
        ]));
        assert!(!reader_boundary_notices_only(&vec![
            boundary(),
            widget_action(PortalListAction::Scroll)
        ]));
    }

    #[test]
    fn deferred_reader_taps_inspect_widget_payloads() {
        let ruby_click = widget_action(RubyWordAction::Clicked {
            word: "solitude".into(),
            gloss: "孤独".into(),
            anchor: dvec2(100.0, 200.0),
            bounds: Rect {
                pos: dvec2(80.0, 184.0),
                size: dvec2(40.0, 26.0),
            },
        });
        let link_click = widget_action(makepad_widgets::html::HtmlLinkAction::Clicked {
            url: "chapter.xhtml".into(),
            key_modifiers: Default::default(),
        });
        assert!(reader_tap_opens_inline(&ruby_click));
        assert!(reader_tap_opens_inline(&link_click));
        // Ruby word cards open immediately without waiting for the 500 ms
        // double-tap timer; links still defer so double-click can select words.
        assert!(!reader_tap_selectable_inline(&ruby_click));
        assert!(reader_tap_selectable_inline(&link_click));
        assert!(!reader_tap_opens_inline(&widget_action(
            ButtonAction::Clicked(Default::default())
        )));
        let toolbar: Action = Box::new(ReaderToolbarTap);
        assert!(!reader_tap_opens_inline(&toolbar));
    }

    #[test]
    fn modal_dismissals_always_reach_the_draft_owner() {
        let actions = vec![widget_action(ModalAction::Dismissed)];
        assert!(!app_action_batch_is_passive(&actions, false));
        assert!(!app_action_batch_is_passive(&actions, true));
    }

    #[test]
    fn clicks_and_custom_actions_in_scroll_batches_are_never_skipped() {
        let actions = vec![
            widget_action(ShelfListAction::Scroll),
            widget_action(ButtonAction::Clicked(Default::default())),
        ];
        assert!(!app_action_batch_is_passive(&actions, false));
        assert!(!app_action_batch_is_passive(&actions, true));
        let actions: ActionsBuf = vec![
            widget_action(ShelfListAction::Scroll),
            Box::new(ReaderToolbarTap),
        ];
        assert!(!app_action_batch_is_passive(&actions, false));
        assert!(!app_action_batch_is_passive(
            &vec![widget_action(ViewAction::FingerUp(FingerUpEvent {
                window_id: WindowId(0, 0),
                abs: dvec2(0.0, 0.0),
                abs_start: dvec2(0.0, 0.0),
                capture_time: 1.0,
                time: 1.1,
                digit_id: Default::default(),
                device: DigitDevice::Mouse {
                    button: MouseButton::PRIMARY
                },
                has_long_press_occurred: false,
                tap_count: 1,
                modifiers: Default::default(),
                rect: Default::default(),
                is_over: true,
                is_sweep: false,
                cancelled: false,
            }))],
            false
        ));
    }
}
