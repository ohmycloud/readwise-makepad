//! Declarative Makepad 2.0 UI composition for ReadWise.
//!
//! Registers shared templates, page prototypes, and modals in topological order
//! before assembling the root `Window` inside `startup()`.

mod modals;
mod page_settings;
mod page_themes;
mod pages_library;
mod pages_reader;
mod pages_study;
mod templates;

use crate::app::App;
use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let MobileTab = ButtonFlatter{
        width: Fill height: 58
        margin: 0 padding: 0
        flow: Down spacing: 4 align: Center
        icon_walk: Walk{width: 22 height: 22}
        label_walk: Walk{width: Fit height: Fit}
        draw_text.text_style.font_size: 10
    }

    let SidebarNavItem = ButtonFlatter{
        width: Fill height: 36 margin: 0 spacing: 10
        padding: Inset{left: 12 right: 10}
        align: Align{x: 0.0 y: 0.5}
        icon_walk: Walk{width: 17 height: 17}
        draw_bg +: {
            border_size: 0.0
            border_radius: 3.5
            border_color: theme.color_highlight
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.box(0.0, 0.0, self.rect_size.x, self.rect_size.y, self.border_radius)
                sdf.fill(self.face_fill())
                if self.border_size > 0.5 {
                    let bar_h = max(14.0, self.rect_size.y - 16.0)
                    sdf.box(0.0, (self.rect_size.y - bar_h) * 0.5, 3.0, bar_h, 1.5)
                    sdf.fill(self.border_color)
                }
                return sdf.result
            }
        }
    }

    startup() do #(App::script_component(vm)){
        ui: Root{
            main_window := Window{
                window.title: "ReadWise"
                window.inner_size: vec2(1080, 720)
                caption_bar +: {
                    new_batch: true
                    caption_label +: {
                        flow: Overlay
                        label +: {visible: false}
                        reader_titlebar := View{
                            visible: false
                            width: Fill height: Fill
                            flow: Right
                            align: Align{y: 0.5}
                            padding: Inset{left: 92 right: 18 top: 0 bottom: 4}
                            reader_titlebar_left := View{
                                width: 160 height: Fit
                                flow: Right spacing: 3 align: Align{y: 0.5}
                                reader_titlebar_left_buttons := View{
                                    visible: false
                                    width: Fit height: Fit
                                    flow: Right spacing: 3 align: Align{y: 0.5}
                                    titlebar_back_btn := ButtonFlatterIcon{
                                        width: 28 height: 28 padding: 0 margin: 0 icon_walk: Walk{width: 14 height: 14}
                                        draw_bg +: {border_size: 0.0 border_radius: 4.0}
                                        draw_icon +: {svg: crate_resource("self:resources/icons/reader_back.svg")}
                                    }
                                    titlebar_back_divider := SolidView{
                                        width: 1 height: 14
                                        margin: Inset{left: 4 right: 4}
                                        draw_bg.color: #xd5cdbd99
                                    }
                                    titlebar_toc_btn := ButtonFlatterIcon{
                                        width: 28 height: 28 padding: 0 margin: 0 icon_walk: Walk{width: 14 height: 14}
                                        draw_bg +: {border_size: 0.0 border_radius: 4.0}
                                        draw_icon +: {svg: crate_resource("self:resources/icons/reader_contents.svg")}
                                    }
                                    titlebar_bookmarks_btn := ButtonFlatterIcon{
                                        width: 28 height: 28 padding: 0 margin: 0 icon_walk: Walk{width: 14 height: 14}
                                        draw_bg +: {border_size: 0.0 border_radius: 4.0}
                                        draw_icon +: {svg: crate_resource("self:resources/icons/reader_bookmarks.svg")}
                                    }
                                    titlebar_notes_btn := ButtonFlatterIcon{
                                        width: 28 height: 28 padding: 0 margin: 0 icon_walk: Walk{width: 14 height: 14}
                                        draw_bg +: {border_size: 0.0 border_radius: 4.0}
                                        draw_icon +: {svg: crate_resource("self:resources/icons/reader_notes.svg")}
                                    }
                                }
                            }
                            reader_titlebar_title_slot := View{
                                width: Fill height: Fit
                                align: Center
                                titlebar_reader_title := Label{
                                    text: "阅读"
                                    draw_text.text_style.font_size: 14
                                }
                            }
                            reader_titlebar_right := View{
                                width: 234 height: Fit
                                flow: Right spacing: 3
                                align: Align{x: 1.0 y: 0.5}
                                reader_titlebar_right_buttons := View{
                                    visible: false
                                    width: Fit height: Fit
                                    flow: Right spacing: 3 align: Align{y: 0.5}
                                    titlebar_appearance_btn := ButtonFlatter{
                                        width: 28 height: 28 padding: 0 margin: 0 text: "aA"
                                        draw_bg +: {border_size: 0.0 border_radius: 4.0}
                                        draw_text.text_style.font_size: 11.5
                                    }
                                    titlebar_search_btn := ButtonFlatterIcon{
                                        width: 28 height: 28 padding: 0 margin: 0 icon_walk: Walk{width: 14 height: 14}
                                        draw_bg +: {border_size: 0.0 border_radius: 4.0}
                                        draw_icon +: {svg: crate_resource("self:resources/icons/reader_search.svg")}
                                    }
                                    titlebar_bookmark_btn := ButtonFlatterIcon{
                                        width: 28 height: 28 padding: 0 margin: 0 icon_walk: Walk{width: 14 height: 14}
                                        draw_bg +: {border_size: 0.0 border_radius: 4.0}
                                        draw_icon +: {svg: crate_resource("self:resources/icons/reader_bookmark.svg")}
                                    }
                                    titlebar_bookmark_filled_btn := ButtonFlatterIcon{
                                        visible: false
                                        width: 28 height: 28 padding: 0 margin: 0 icon_walk: Walk{width: 14 height: 14}
                                        draw_bg +: {border_size: 0.0 border_radius: 4.0}
                                        draw_icon +: {svg: crate_resource("self:resources/icons/reader_bookmark_filled.svg")}
                                    }
                                }
                            }
                        }
                    }
                }
                body +: {
                    flow: Overlay
                    app_content := View{
                        width: Fill height: Fill
                        flow: Right
                        sidebar := SolidView{
                        width: 172 height: Fill
                        flow: Down padding: Inset{left: 10 right: 10 top: 14 bottom: 12} spacing: 2
                        draw_bg.color: theme.color_bg_app
                        app_title := Label{
                            padding: Inset{left: 12 right: 10 top: 2 bottom: 14}
                            text: "ReadWise"
                            draw_text.text_style: theme.font_bold{font_size: 17}
                        }
                        nav_library := SidebarNavItem{
                            draw_icon +: {svg: crate_resource("self:resources/icons/nav_shelf.svg")}
                            text: "书库"
                        }
                        nav_reader := SidebarNavItem{
                            draw_icon +: {svg: crate_resource("self:resources/icons/nav_reading.svg")}
                            text: "阅读"
                        }
                        nav_vocab := SidebarNavItem{
                            draw_icon +: {svg: crate_resource("self:resources/icons/nav_vocab.svg")}
                            text: "生词本"
                        }
                        nav_statistics := SidebarNavItem{
                            draw_icon +: {svg: crate_resource("self:resources/icons/nav_time.svg")}
                            text: "统计"
                        }
                        nav_chat := SidebarNavItem{
                            draw_icon +: {svg: crate_resource("self:resources/icons/nav_chat.svg")}
                            text: "AI 对话"
                        }
                        nav_skills := SidebarNavItem{
                            draw_icon +: {svg: crate_resource("self:resources/icons/nav_skills.svg")}
                            text: "AI 技能"
                        }
                        nav_themes := SidebarNavItem{
                            draw_icon +: {svg: crate_resource("self:resources/icons/nav_themes.svg")}
                            text: "主题"
                        }
                        sidebar_fill := View{ width: Fill height: Fill }
                        db_status := Label{
                            visible: false
                            width: Fill
                            padding: Inset{left: 12 right: 6 bottom: 6}
                            text: ""
                            draw_text.text_style.font_size: 9.5
                        }
                        sidebar_footer_divider := SolidView{
                            width: Fill height: 1
                            margin: Inset{left: 8 right: 8 top: 6 bottom: 6}
                            draw_bg.color: theme.color_bevel
                        }
                        nav_settings := SidebarNavItem{
                            draw_icon +: {svg: crate_resource("self:resources/icons/reader_settings.svg")}
                            text: "设置"
                        }
                    }
                    sidebar_divider := SolidView{
                        width: 1 height: Fill
                        draw_bg.color: theme.color_bevel
                    }
                    main_column := SolidView{
                        width: Fill height: Fill
                        new_batch: true
                        flow: Down
                        draw_bg.color: theme.color_bg_app
                        mobile_safe_top := SolidView{
                            visible: false
                            width: Fill height: 0
                            draw_bg.color: theme.color_bg_app
                        }
                        profile_back_bar := View{
                            visible: false width: Fill height: 48
                            flow: Right spacing: 8 padding: Inset{left: 12 right: 16 top: 4 bottom: 4}
                            align: Align{y: 0.5}
                            profile_back := ButtonFlatter{
                                text: "我" height: 40 margin: 0 spacing: 6
                                icon_walk: Walk{width: 16 height: 16}
                                draw_icon +: {svg: crate_resource("self:resources/icons/reader_back.svg")}
                            }
                            profile_detail_title := Label{width: Fill text: "" draw_text.text_style.font_size: 13}
                        }
                        pages := PageFlip{
                            width: Fill height: Fill
                            active_page: @page_library

                            page_library := PageLibrary{}
                            page_reader := PageReader{}
                            page_vocab := PageVocab{}
                            page_reading_home := PageReadingHome{}
                            page_profile := PageProfile{}
                            page_notes := PageNotes{}
                            page_statistics := PageStatistics{}
                            page_chat := PageChat{}
                            page_skills := PageSkills{}
                            page_themes := PageThemes{}
                            page_settings := PageSettings{}
                        }
                        mobile_nav := SolidView{
                            visible: false
                            width: Fill height: Fit
                            new_batch: true
                            flow: Down
                            padding: Inset{left: 4 right: 4 top: 5 bottom: 5}
                            draw_bg.color: theme.color_bg_app
                            mobile_nav_tabs := View{
                                width: Fill height: 58 flow: Right spacing: 0
                                mobile_nav_reader := MobileTab{text: "阅读" draw_icon +: {svg: crate_resource("self:resources/icons/nav_reading.svg")}}
                                mobile_nav_library := MobileTab{text: "书架" draw_icon +: {svg: crate_resource("self:resources/icons/nav_shelf.svg")}}
                                mobile_nav_vocab := MobileTab{text: "词汇" draw_icon +: {svg: crate_resource("self:resources/icons/nav_vocab.svg")}}
                                mobile_nav_profile := MobileTab{text: "我" draw_icon +: {svg: crate_resource("self:resources/icons/nav_profile.svg")}}
                            }
                        }
                        keyboard_spacer := View{
                            visible: false
                            width: Fill height: 0
                        }
                    }
                    }
                    vocab_review_stage := mod.widgets.VocabReviewStage{}
                    reader_image_modal := ReaderImageModal{}
                    library_import_modal := LibraryImportModal{}
                    reader_customise_modal := ReaderCustomiseModal{}
                    library_tag_modal := LibraryTagModal{}
                    library_delete_modal := LibraryDeleteModal{}
                    library_rename_modal := LibraryRenameModal{}
                }
            }
        }
    }
}

/// Registers all UI templates, pages, modals, and evaluates the root `App` tree.
pub fn register_and_build(vm: &mut ScriptVm) -> ScriptValue {
    templates::script_mod(vm);
    pages_library::script_mod(vm);
    pages_reader::script_mod(vm);
    pages_study::script_mod(vm);
    page_themes::script_mod(vm);
    page_settings::script_mod(vm);
    modals::script_mod(vm);
    self::script_mod(vm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_ui_index::AppUiIndex;

    #[test]
    fn modular_script_mod_evaluates_cleanly_and_mounts_all_pages_and_modals() {
        let mut cx = Cx::new(Box::new(|_, _| {}));
        let (mut app, script_value, errors) = cx.with_vm(|vm| {
            vm.bx.captured_errors = Some(Vec::new());
            let value = <App as AppMain>::script_mod(vm);
            let mut app = <App as ScriptNew>::script_from_value(vm, value);
            <App as AppMain>::after_new_from_script(vm, &mut app);
            let errors = vm.take_errors();
            (app, value, errors)
        });
        assert!(
            errors.is_empty(),
            "modular script_mod! emitted Splash VM errors:\n{}",
            errors.join("\n")
        );
        assert!(
            script_value.as_object().is_some(),
            "App::script_mod must return the root App script object"
        );

        let mut index = AppUiIndex::default();
        index.begin_projection(&app.ui);
        for control in [
            id!(main_window),
            id!(sidebar),
            id!(pages),
            id!(mobile_nav),
            id!(reader_image_modal),
            id!(library_import_modal),
            id!(reader_customise_modal),
            id!(reader_customise_card),
            id!(library_tag_modal),
            id!(library_delete_modal),
            id!(library_rename_modal),
        ] {
            assert!(
                !index.widget(&cx, &[control]).is_empty(),
                "expected top-level control `{control}` to be mounted"
            );
        }

        let pages = app.ui.page_flip(&cx, ids!(pages));
        for (page_id, probe) in [
            (id!(page_library), id!(book_shelf)),
            (id!(page_reader), id!(chapter_list)),
            (id!(page_vocab), id!(vocab_list)),
            (id!(page_reading_home), id!(reading_continue)),
            (id!(page_profile), id!(profile_tools)),
            (id!(page_notes), id!(all_notes_list)),
            (id!(page_statistics), id!(reading_chart_card)),
            (id!(page_chat), id!(chat_list)),
            (id!(page_skills), id!(skill_list)),
            (id!(page_themes), id!(theme_cards_grid)),
            (id!(page_settings), id!(english_level_choice)),
        ] {
            let page = pages
                .set_active_page(&mut cx, page_id)
                .unwrap_or_else(|| panic!("PageFlip missing page `{page_id}`"));
            assert!(
                !page.widget(&cx, &[probe]).is_empty(),
                "page `{page_id}` missing expected widget `{probe}`"
            );
        }

        // Verify runtime theme projection of the word card scrollbar emits zero VM errors
        // and preserves card_body's mounted children across subsequent reloads.
        let card_body = app.ui.widget(&cx, ids!(card_body));
        assert!(!card_body.is_empty(), "expected card_body to be mounted");
        cx.with_vm(|vm| vm.bx.captured_errors = Some(Vec::new()));
        let palette = crate::app::reader_scene_palette(
            readwise_core::settings::ReaderBackground::Sepia,
            crate::app::ReaderTheme::Light,
        );
        crate::reader_paint::apply_scroll_view_bar_palette(
            &mut cx,
            card_body.clone(),
            palette.border,
            palette.muted,
            palette.text,
        );
        let bar_errors = cx.with_vm(|vm| vm.take_errors());
        assert!(
            bar_errors.is_empty(),
            "apply_scroll_view_bar_palette emitted Splash VM errors:\n{}",
            bar_errors.join("\n")
        );
        assert!(
            !card_body.widget(&cx, ids!(card_gloss)).is_empty()
                && !card_body.widget(&cx, ids!(card_gloss_row_0)).is_empty()
                && !card_body.widget(&cx, ids!(card_context_group)).is_empty(),
            "apply_scroll_view_bar_palette must preserve card_body children"
        );
        let card_body_ref = card_body.as_view();
        let card_body_view = card_body_ref
            .borrow()
            .expect("card_body should borrow as View");
        assert_eq!(
            card_body_view.layout.flow,
            Flow::Down,
            "apply_scroll_view_bar_palette must preserve card_body Flow::Down so senses and context stack vertically"
        );
        assert!(
            (card_body_view.layout.spacing - 8.0).abs() < f64::EPSILON,
            "apply_scroll_view_bar_palette must preserve card_body vertical spacing"
        );
        drop(card_body_view);

        // Verify Theme Studio activation, customizer tab isolation, favorite isolation,
        // and paint-only ColorTheme switching emit zero VM errors without invalidating pagination.
        app.activate_page(&mut cx, crate::app::AppPage::Themes);
        assert!(
            !app.ui.widget(&cx, ids!(themes_customizer_section)).visible(),
            "customizer must stay hidden outside the Custom filter tab"
        );
        assert!(
            !app.ui
                .widget(&cx, ids!(theme_card_0))
                .widget(&cx, ids!(card_custom_bar))
                .visible(),
            "favorite/edit bar must stay hidden outside the Custom filter tab"
        );
        app.themes.filter = crate::app::controllers::ThemeFilter::Custom;
        app.refresh_themes_page(&mut cx, true);
        assert!(
            app.ui.widget(&cx, ids!(themes_customizer_section)).visible(),
            "customizer must show on the Custom filter tab"
        );
        // Every word in the Theme Studio live preview and preset card specimen must use an
        // identical vertical wrapper padding and zero Label padding so Makepad's Label::draw_walk
        // (which applies Label.padding as margin twice) never lifts glossed words off the baseline.
        let read_label_padding = |cx: &mut Cx, lbl: &LabelRef| -> Inset {
            let lbl_borrow = lbl.borrow().expect("widget should borrow as Label");
            cx.with_vm(|vm| {
                let obj = lbl_borrow.script_to_value(vm);
                let pad_val = vm.bx.heap.value(obj.into(), id!(padding).into(), vm.thread().trap.pass());
                Inset::script_from_value(vm, pad_val)
            })
        };
        for (wrap_id, label_id) in [
            (id!(theme_preview_hl_pill), id!(theme_preview_hl_text)),
            (id!(theme_preview_text_a_wrap), id!(theme_preview_text_a)),
            (id!(theme_preview_word_0_wrap), id!(theme_preview_word_0)),
            (id!(theme_preview_word_1_wrap), id!(theme_preview_word_1)),
            (id!(theme_preview_text_b_wrap), id!(theme_preview_text_b)),
            (id!(theme_preview_word_2_wrap), id!(theme_preview_word_2)),
            (id!(theme_preview_text_mid_wrap), id!(theme_preview_text_mid)),
            (id!(theme_preview_sel_pill), id!(theme_preview_sel_text)),
            (id!(theme_preview_text_c_wrap), id!(theme_preview_text_c)),
        ] {
            let wrap = app.ui.view(&cx, &[wrap_id]);
            let wrap_borrow = wrap
                .borrow()
                .unwrap_or_else(|| panic!("preview wrapper `{wrap_id}` should borrow as View"));
            assert!(
                (wrap_borrow.layout.padding.top - 2.0).abs() < f64::EPSILON
                    && (wrap_borrow.layout.padding.bottom - 2.0).abs() < f64::EPSILON,
                "preview wrapper `{wrap_id}` must keep top/bottom padding = 2.0 for uniform baseline, got {:?}",
                wrap_borrow.layout.padding
            );
            drop(wrap_borrow);
            let lbl = app.ui.label(&cx, &[label_id]);
            let pad = read_label_padding(&mut cx, &lbl);
            assert!(
                pad.left == 0.0 && pad.right == 0.0 && pad.top == 0.0 && pad.bottom == 0.0,
                "preview label `{label_id}` must have zero padding so Label::draw_walk does not double-shift it, got {pad:?}"
            );
            let lbl_borrow = lbl
                .borrow()
                .unwrap_or_else(|| panic!("preview label `{label_id}` should borrow as Label"));
            assert!(
                (lbl_borrow.draw_text.text_style.font_size - 13.0).abs() < f32::EPSILON,
                "preview label `{label_id}` must share font_size 13.0"
            );
        }
        let card0 = app.ui.widget(&cx, ids!(theme_card_0));
        for (wrap_id, label_id) in [
            (id!(card_sample_article_wrap), id!(card_sample_article)),
            (id!(card_sample_word_0_wrap), id!(card_sample_word_0)),
            (id!(card_sample_hl), id!(card_sample_hl_text)),
        ] {
            let wrap = card0.view(&cx, &[wrap_id]);
            let wrap_borrow = wrap
                .borrow()
                .unwrap_or_else(|| panic!("card wrapper `{wrap_id}` should borrow as View"));
            assert!(
                (wrap_borrow.layout.padding.top - 1.0).abs() < f64::EPSILON
                    && (wrap_borrow.layout.padding.bottom - 1.0).abs() < f64::EPSILON,
                "card wrapper `{wrap_id}` must keep top/bottom padding = 1.0 for uniform baseline, got {:?}",
                wrap_borrow.layout.padding
            );
            drop(wrap_borrow);
            let lbl = card0.label(&cx, &[label_id]);
            let pad = read_label_padding(&mut cx, &lbl);
            assert!(
                pad.left == 0.0 && pad.right == 0.0 && pad.top == 0.0 && pad.bottom == 0.0,
                "card label `{label_id}` must have zero padding so Label::draw_walk does not double-shift it, got {pad:?}"
            );
            let lbl_borrow = lbl
                .borrow()
                .unwrap_or_else(|| panic!("card label `{label_id}` should borrow as Label"));
            assert!(
                (lbl_borrow.draw_text.text_style.font_size - 11.0).abs() < f32::EPSILON,
                "card label `{label_id}` must share font_size 11.0"
            );
        }
        app.themes.filter = crate::app::controllers::ThemeFilter::All;
        app.refresh_themes_page(&mut cx, false);
        assert!(
            !app.ui.widget(&cx, ids!(themes_customizer_section)).visible(),
            "customizer must hide again when leaving the Custom filter tab"
        );
        let content_version_before =
            crate::app::state::READER_CONTENT_VERSION.load(std::sync::atomic::Ordering::Relaxed);
        let second_theme = readwise_core::themes::ColorTheme::builtin_themes()[2].clone();
        cx.with_vm(|vm| vm.bx.captured_errors = Some(Vec::new()));
        app.apply_color_theme(&mut cx, second_theme, false);
        let theme_errors = cx.with_vm(|vm| vm.take_errors());
        assert!(
            theme_errors.is_empty(),
            "apply_color_theme emitted Splash VM errors:\n{}",
            theme_errors.join("\n")
        );
        assert_eq!(
            crate::app::state::READER_CONTENT_VERSION.load(std::sync::atomic::Ordering::Relaxed),
            content_version_before,
            "switching ColorTheme must be paint-only and never invalidate reader content"
        );

        // Verify FSRS contextual review UI & US/UK pronunciation controls mount cleanly and work.
        crate::app::state::VOCAB_AUTO_SPEAK.store(false, std::sync::atomic::Ordering::Relaxed);
        app.activate_page(&mut cx, crate::app::AppPage::Vocab);
        app.replace_vocab_entries(
            &mut cx,
            vec![readwise_core::vocab::models::VocabBookEntry {
                lemma: "solitude".to_string(),
                word: "solitude".to_string(),
                gloss: Some("独处；静谧".to_string()),
                level: Some(3),
                context_sentence: Some("In the hush of serene solitude.".to_string()),
                book_id: None,
                book_title: Some("Sample Book".to_string()),
                status: "learning".to_string(),
                review_count: 0,
                fsrs_state: 0,
                fsrs_stability: 0.0,
                fsrs_difficulty: 0.0,
                fsrs_due_at: 0,
                fsrs_last_review_at: None,
                fsrs_lapses: 0,
                created_at: 1_700_000_000_000,
                updated_at: 1_700_000_000_000,
            }],
        );
        app.start_vocab_review(&mut cx, vec!["solitude".to_string()]);
        assert!(
            app.ui.widget(&cx, ids!(vocab_review_stage)).visible()
                && app.ui.widget(&cx, ids!(vocab_review_card_body)).visible()
                && !app.ui.widget(&cx, ids!(vocab_review_done_box)).visible(),
            "Zen paper review stage must open cleanly with active card body"
        );
        assert!(
            app.ui.widget(&cx, ids!(vocab_review_context_box)).visible(),
            "context box must be visible when the word has an original book sentence"
        );
        assert!(
            app.ui
                .label(&cx, ids!(vocab_review_context))
                .text()
                .contains("【solitude】"),
            "FSRS review context sentence must highlight target word"
        );
        assert!(
            app.ui
                .widget(&cx, ids!(vocab_review_answer_box))
                .borrow::<crate::app::widgets::VocabGlossVeil>()
                .expect("vocab_review_answer_box should borrow as VocabGlossVeil")
                .reveal
                == 0.0,
            "diagonal-hatch veil must start opaque (reveal = 0.0) before revealing"
        );
        assert!(
            app.ui.widget(&cx, ids!(vocab_review_reveal)).visible()
                && !app.ui.widget(&cx, ids!(vocab_review_good)).visible(),
            "FSRS rating buttons must stay hidden until definition is revealed"
        );
        app.reveal_vocab_review(&mut cx);
        let pump_veil = |cx: &mut Cx, app: &mut App, time: f64| {
            let mut set = std::collections::HashSet::new();
            set.insert(NextFrame(cx.next_frame_id()));
            let event = Event::NextFrame(NextFrameEvent {
                set,
                time,
                frame: 1,
            });
            app.ui.handle_event(cx, &event, &mut Scope::empty());
        };
        pump_veil(&mut cx, &mut app, 1.0);
        pump_veil(&mut cx, &mut app, 1.34);
        let mid_reveal = app
            .ui
            .widget(&cx, ids!(vocab_review_answer_box))
            .borrow::<crate::app::widgets::VocabGlossVeil>()
            .unwrap()
            .reveal;
        assert!(
            mid_reveal > 0.35 && mid_reveal < 0.70,
            "particle dissolve must advance smoothly mid-animation, got reveal={mid_reveal}"
        );
        pump_veil(&mut cx, &mut app, 1.80);
        let answer_box = app.ui.widget(&cx, ids!(vocab_review_answer_box));
        let end_veil = answer_box
            .borrow::<crate::app::widgets::VocabGlossVeil>()
            .unwrap();
        assert!(
            (end_veil.reveal - 1.0).abs() < 0.001 && !end_veil.dissolving,
            "particle dissolve must finish cleanly at reveal=1.0"
        );
        drop(end_veil);
        for rating_btn in [
            id!(vocab_review_again),
            id!(vocab_review_hard),
            id!(vocab_review_good),
            id!(vocab_review_easy),
        ] {
            assert!(
                app.ui.widget(&cx, &[rating_btn]).visible(),
                "FSRS rating button `{rating_btn}` must show after reveal"
            );
            assert!(
                app.ui.button(&cx, &[rating_btn]).text().contains('·'),
                "FSRS rating button `{rating_btn}` must include scheduled interval preview"
            );
        }
        // When a word has no context sentence, hide the context box so the diagonal-hatch
        // veil sits directly below the word without placeholder prose.
        app.replace_vocab_entries(
            &mut cx,
            vec![readwise_core::vocab::models::VocabBookEntry {
                lemma: "criticism".to_string(),
                word: "criticism".to_string(),
                gloss: Some("批评".to_string()),
                level: Some(2),
                context_sentence: None,
                book_id: None,
                book_title: None,
                status: "learning".to_string(),
                review_count: 0,
                fsrs_state: 0,
                fsrs_stability: 0.0,
                fsrs_difficulty: 0.0,
                fsrs_due_at: 0,
                fsrs_last_review_at: None,
                fsrs_lapses: 0,
                created_at: 1_700_000_000_000,
                updated_at: 1_700_000_000_000,
            }],
        );
        app.start_vocab_review(&mut cx, vec!["criticism".to_string()]);
        assert!(
            !app.ui.widget(&cx, ids!(vocab_review_context_box)).visible(),
            "words without a context sentence must hide vocab_review_context_box"
        );
        assert!(
            app.ui
                .widget(&cx, ids!(vocab_review_answer_box))
                .borrow::<crate::app::widgets::VocabGlossVeil>()
                .unwrap()
                .reveal
                == 0.0,
            "starting a new review card must immediately reset veil reveal back to 0.0"
        );
        // Verify 20-word lightweight grouping caps large due backlogs and shows group completion.
        let many_entries: Vec<_> = (0..25)
            .map(|i| readwise_core::vocab::models::VocabBookEntry {
                lemma: format!("word{i}"),
                word: format!("word{i}"),
                gloss: Some("释义".to_string()),
                level: Some(3),
                context_sentence: None,
                book_id: None,
                book_title: None,
                status: "learning".to_string(),
                review_count: 0,
                fsrs_state: 0,
                fsrs_stability: 0.0,
                fsrs_difficulty: 0.0,
                fsrs_due_at: 0,
                fsrs_last_review_at: None,
                fsrs_lapses: 0,
                created_at: 1_700_000_000_000 + i,
                updated_at: 1_700_000_000_000 + i,
            })
            .collect();
        app.replace_vocab_entries(&mut cx, many_entries);
        assert!(
            app.ui.button(&cx, ids!(vocab_start_review)).text().contains("20 / 25"),
            "start review button must show 20-word group cap out of total due"
        );
        app.start_next_vocab_review_group(&mut cx);
        assert_eq!(
            app.vocab.review_round_size, 20,
            "start_next_vocab_review_group must cap each group to 20 words"
        );
        // Bug 1 regression: quick Space KeyDown + KeyUp on the first card must reveal
        // and stay revealed even if `vocab_start_review` held focus beforehand.
        let space_event = KeyEvent {
            key_code: KeyCode::Space,
            is_repeat: false,
            modifiers: KeyModifiers::default(),
            time: 2.0,
        };
        <App as AppMain>::handle_event(&mut app, &mut cx, &Event::KeyDown(space_event));
        <App as AppMain>::handle_event(&mut app, &mut cx, &Event::KeyUp(space_event));
        assert!(
            app.vocab.review_revealed,
            "quick Space press+release must keep first review card revealed"
        );
        assert!(
            app.ui
                .widget(&cx, ids!(vocab_review_answer_box))
                .borrow::<crate::app::widgets::VocabGlossVeil>()
                .unwrap()
                .dissolving,
            "KeyUp(Space) must not reset the veil back to hidden"
        );
        // Bug 2 regression: fixed-height scrollable gloss box + top-anchored stage prevent
        // vertical card jitter between short and multi-line definitions.
        assert!(
            !app.ui.widget(&cx, ids!(vocab_review_gloss_scroll)).is_empty(),
            "vocab_review_gloss_scroll must be mounted inside vocab_review_answer_box"
        );
        assert!(
            matches!(
                app.ui
                    .widget(&cx, ids!(vocab_review_answer_box))
                    .borrow::<crate::app::widgets::VocabGlossVeil>()
                    .unwrap()
                    .view
                    .walk
                    .height,
                Size::Fixed(h) if h >= 90.0
            ),
            "vocab_review_answer_box must use a fixed height to prevent vertical jitter"
        );
        assert!(
            app.ui
                .view(&cx, ids!(vocab_review_scroll))
                .borrow()
                .unwrap()
                .layout
                .align
                .y
                == 0.0,
            "vocab_review_scroll must be top-anchored so switching cards never bounces vertically"
        );
        // Submitting a rating must not hide the action row while saving, or the card
        // bottom collapses upward for a frame before the next card appears.
        app.submit_vocab_review_fsrs(&mut cx, readwise_core::vocab::fsrs::FsrsRating::Hard);
        assert!(
            app.vocab.review_pending && app.ui.widget(&cx, ids!(vocab_review_hard)).visible(),
            "rating buttons must remain visible while saving so card height never collapses"
        );
        app.vocab.review_pending = false;
        // Mobile responsive layout regression: dedicated full-width progress row and
        // single-row 4-column FSRS rating buttons with compact two-line labels.
        cx.with_vm(|vm| vm.bx.captured_errors = Some(Vec::new()));
        app.nav.compact_layout = true;
        app.sync_vocab_review_stage_layout(&mut cx);
        let compact_errors = cx.with_vm(|vm| vm.take_errors());
        assert!(
            compact_errors.is_empty(),
            "sync_vocab_review_stage_layout(compact=true) emitted Splash VM errors:\n{}",
            compact_errors.join("\n")
        );
        assert!(
            app.ui.widget(&cx, ids!(vocab_review_progress_mobile)).visible()
                && !app.ui.widget(&cx, ids!(vocab_review_progress_col)).visible(),
            "compact mobile layout must place progress bar on its own full-width row"
        );
        assert!(
            matches!(
                app.ui
                    .view(&cx, ids!(vocab_review_actions))
                    .borrow()
                    .unwrap()
                    .layout
                    .flow,
                Flow::Right { wrap: false, .. }
            ),
            "FSRS rating buttons must stay on a single non-wrapping row"
        );
        for rating_btn in [
            id!(vocab_review_again),
            id!(vocab_review_hard),
            id!(vocab_review_good),
            id!(vocab_review_easy),
        ] {
            let text = app.ui.button(&cx, &[rating_btn]).text();
            assert!(
                !text.contains('\n') && text.contains('·'),
                "compact mobile rating button `{rating_btn}` must stay single-line with interval, got `{text}`"
            );
        }
        app.nav.compact_layout = false;
        app.sync_vocab_review_stage_layout(&mut cx);
        app.show_vocab_review_round_complete(&mut cx);
        assert!(
            app.ui.widget(&cx, ids!(vocab_review_stage)).visible()
                && app.ui.widget(&cx, ids!(vocab_review_done_box)).visible()
                && !app.ui.widget(&cx, ids!(vocab_review_card_body)).visible(),
            "completing a 20-word group must show the in-stage completion view"
        );
        let next_accent = app.toggle_pronunciation_accent(&mut cx);
        assert_eq!(
            next_accent,
            readwise_core::settings::PronunciationAccent::Uk,
            "toggling default US accent must switch to UK"
        );
        assert!(
            !app.ui.widget(&cx, ids!(card_accent_btn)).is_empty()
                && !app.ui.widget(&cx, ids!(card_speak_context_btn)).is_empty(),
            "word card must mount accent toggle and sentence speak buttons"
        );
        app.finish_vocab_review(&mut cx, "");
        assert!(
            !app.ui.widget(&cx, ids!(vocab_review_stage)).visible(),
            "finishing review must hide vocab_review_stage"
        );

        // Verify SettingsColorSwatch watercolor loop actually advances `draw_bg.anim_time`
        // across NextFrame ticks (even after hover ran first) on the aA popup and stops on close.
        app.activate_page(&mut cx, crate::app::AppPage::Reader);
        app.open_reader_customise(&mut cx);
        let hl0 = app.ui.button(&cx, ids!(reader_customise_highlight_yellow));
        let hl1 = app.ui.button(&cx, ids!(reader_customise_highlight_green));
        {
            // Simulate hover on an unselected swatch before selecting it to ensure
            // `state_object.draw_bg` populated by `hover.on` never breaks `time.on`.
            let mut b1 = hl1.borrow_mut().expect("hl1 should borrow as Button");
            b1.animator_play(&mut cx, ids!(hover.on));
        }
        let pump_frame = |cx: &mut Cx, app: &mut App, time: f64| {
            let mut set = std::collections::HashSet::new();
            set.insert(NextFrame(cx.next_frame_id()));
            let event = Event::NextFrame(NextFrameEvent {
                set,
                time,
                frame: 1,
            });
            app.ui.handle_event(cx, &event, &mut Scope::empty());
        };
        let read_anim_time = |cx: &mut Cx, btn: &ButtonRef| -> f32 {
            let mut val = [f32::NAN];
            let b = btn.borrow().expect("swatch should borrow as Button");
            b.draw_bg.draw_vars.get_instance(cx, id!(anim_time), &mut val);
            val[0]
        };
        assert!(
            hl0.borrow()
                .expect("hl0 should borrow as Button")
                .animator_field()
                .is_track_animating(id!(time)),
            "selected SettingsColorSwatch must start its watercolor loop on aA Theme tab"
        );
        assert!(
            !hl1.borrow()
                .expect("hl1 should borrow as Button")
                .animator_field()
                .is_track_animating(id!(time)),
            "unselected SettingsColorSwatch must not animate"
        );
        pump_frame(&mut cx, &mut app, 10.0);
        let t0 = read_anim_time(&mut cx, &hl0);
        pump_frame(&mut cx, &mut app, 10.7);
        let t1 = read_anim_time(&mut cx, &hl0);
        pump_frame(&mut cx, &mut app, 11.4);
        let t2 = read_anim_time(&mut cx, &hl0);
        pump_frame(&mut cx, &mut app, 13.5);
        let t3 = read_anim_time(&mut cx, &hl0);
        assert!(
            (t0 - 0.0).abs() < 0.02,
            "expected anim_time ~0.0 at start, got {t0}"
        );
        assert!(
            (t1 - 0.25).abs() < 0.02,
            "expected anim_time ~0.25 at +0.7s, got {t1}"
        );
        assert!(
            (t2 - 0.50).abs() < 0.02,
            "expected anim_time ~0.50 at +1.4s, got {t2}"
        );
        assert!(
            (t3 - 0.25).abs() < 0.02,
            "expected anim_time to wrap smoothly back to ~0.25 at +3.5s (2.8s loop), got {t3}"
        );

        // Now select hl1 (which had hover.on earlier) and confirm its anim_time ramps too.
        if let Some(draft) = app.customise.draft.as_mut() {
            draft.highlight_color_slot = crate::mark_span::MARKER_SLOTS[1];
        }
        app.sync_reader_customise_controls(&mut cx);
        assert!(
            !hl0.borrow()
                .expect("hl0 should borrow as Button")
                .animator_field()
                .is_track_animating(id!(time)),
            "deselected hl0 must stop its watercolor loop"
        );
        assert!(
            hl1.borrow()
                .expect("hl1 should borrow as Button")
                .animator_field()
                .is_track_animating(id!(time)),
            "newly selected hl1 must start its watercolor loop"
        );
        pump_frame(&mut cx, &mut app, 20.0);
        pump_frame(&mut cx, &mut app, 21.4);
        let hovered_t = read_anim_time(&mut cx, &hl1);
        assert!(
            (hovered_t - 0.50).abs() < 0.02,
            "expected hovered-then-selected hl1 anim_time ~0.50 at +1.4s, got {hovered_t}"
        );

        // Closing aA popup must stop all swatch loops so idle reading pays zero animation cost.
        app.close_reader_customise(&mut cx);
        assert!(
            !hl1.borrow()
                .expect("hl1 should borrow as Button")
                .animator_field()
                .is_track_animating(id!(time)),
            "closing aA popup must stop SettingsColorSwatch watercolor loop"
        );

        // Verify both LiveEdit (Apply::Reload) and ScriptReapply run cleanly with zero VM errors.
        let reload_errors = cx.with_vm(|vm| {
            vm.bx.captured_errors = Some(Vec::new());
            let reloaded = vm.with_reload(|vm| <App as AppMain>::script_mod(vm));
            <App as ScriptApply>::script_apply(
                &mut app,
                vm,
                &Apply::Reload,
                &mut Scope::empty(),
                reloaded,
            );
            <App as ScriptApply>::script_apply(
                &mut app,
                vm,
                &Apply::ScriptReapply,
                &mut Scope::empty(),
                reloaded,
            );
            vm.take_errors()
        });
        assert!(
            reload_errors.is_empty(),
            "LiveEdit / ScriptReapply emitted Splash VM errors:\n{}",
            reload_errors.join("\n")
        );
    }
}
