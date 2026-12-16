//! Bookshelf, reading-home, profile, and all-notes page layouts.

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let ProfileMetric = View{
        width: Fill height: 96
        flow: Overlay
        metric_button := ButtonFlat{
            width: Fill height: Fill
            margin: 0 padding: 0
            text: ""
            enable_long_press: true
            draw_bg.border_radius: 12.0
        }
        metric_content := View{
            width: Fill height: Fill
            flow: Down spacing: 8 padding: 12
            new_batch: true
            metric_heading := View{
                width: Fill height: 24
                flow: Right spacing: 8 align: Align{y: 0.5}
                metric_icon := Icon{
                    width: 18 height: 18
                    icon_walk: Walk{width: 18 height: 18}
                }
                metric_title := Label{
                    width: Fill height: Fit
                    text: ""
                    draw_text.text_style: theme.font_bold{font_size: 11}
                }
            }
            metric_description_row := View{
                width: Fill height: Fit padding: Inset{left: 26}
                metric_description := Label{
                    width: Fill height: Fit
                    text: ""
                    draw_text.text_style.font_size: 10
                }
            }
        }
    }
    let ProfileEntry = ButtonFlatter{
        width: Fill height: 54
        margin: 0 padding: Inset{left: 14 right: 14 top: 10 bottom: 10}
        spacing: 12 align: Align{x: 0.0 y: 0.5}
        enable_long_press: true
        icon_walk: Walk{width: 20 height: 20}
        draw_text.text_style.font_size: 12
    }

    mod.widgets.PageLibrary = View{
        width: Fill height: Fill
        flow: Down
        lib_header := View{
            width: Fill height: Fit
            padding: Inset{ left: 24 right: 24 top: 20 bottom: 8 }
            flow: Down spacing: 4
            lib_title_row := View{
                width: Fill height: Fit
                flow: Right spacing: 10
                align: Align{y: 0.5}
                library_title := Label{
                    width: Fill
                    text: "书库"
                    draw_text.text_style: theme.font_bold{font_size: 20}
                }
                library_actions := View{
                    width: Fit height: Fit flow: Right spacing: 10
                    align: Align{y: 0.5}
                library_view_segment := mod.widgets.QuietTabStrip{
                    library_view_list := mod.widgets.AppRadioTab{
                        height: 28
                        padding: Inset{left: 11 right: 11 top: 0 bottom: 0}
                        align: Align{x: 0.5 y: 0.5}
                        text: "列表"
                        draw_bg.color: theme.color_bg_app
                        draw_bg.color_active: theme.color_bg_app
                    }
                    library_view_grid := mod.widgets.AppRadioTab{
                        height: 28
                        padding: Inset{left: 11 right: 11 top: 0 bottom: 0}
                        align: Align{x: 0.5 y: 0.5}
                        text: "网格"
                        draw_bg.color: theme.color_bg_app
                        draw_bg.color_active: theme.color_bg_app
                    }
                }
                import_epub_btn := ButtonFlat{
                    visible: true
                    height: 34
                    padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                    align: Align{x: 0.5 y: 0.5}
                    text: "导入书籍"
                    draw_bg.border_radius: 4.0
                    draw_bg.color: theme.color_bg_app
                    draw_bg.color_focus: theme.color_bg_app
                }
                }
            }
            library_hint := Label{
                width: Fill
                text: "把 EPUB / PDF 拖进窗口，或放入导入目录后重启。"
                draw_text.color: theme.color_label_inner_inactive
                draw_text.text_style.font_size: 9
            }
            library_filter_row := View{
                width: Fill height: Fit
                flow: Right spacing: 8
                align: Align{y: 0.5}
                library_tag_filter_label := Label{
                    text: "标签筛选"
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 9
                }
                library_tag_filter := DropDown{
                    popup_menu_position: mod.widgets.PopupMenuPosition.BelowInput
                    width: 180 height: 32
                    // DropDown defaults to TopLeft for Fit height.
                    // Center the label within our fixed-height field.
                    align: Align{x: 0.0 y: 0.5}
                    padding: Inset{left: 12 right: 24 top: 0 bottom: 0}
                    draw_bg.color: theme.color_bg_app
                    draw_bg.color_focus: theme.color_bg_app
                    labels: ["全部标签"]
                    selected_item: 0
                }
                library_filter_summary := Label{
                    width: Fill
                    text: ""
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 9
                }
            }
        }
        library_body := View{
            width: Fill height: Fill
            flow: Overlay
            library_empty := View{
                // The first real projection decides whether
                // this overlay is needed. Avoid flashing a
                // stale empty state after mobile rotation.
                visible: false
                width: Fill height: Fill
                flow: Down spacing: 8
                align: Center
                library_empty_title := Label{
                    text: "书架为空"
                    draw_text.text_style.font_size: 14
                }
                library_empty_hint := Label{
                    text: "拖入 EPUB / PDF 文件，或放进 ReadWise/import 目录"
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 9
                }
            }
            // Keep the PortalList mounted; it reads the
            // centralized shelf projection in draw_walk.
            book_shelf := mod.widgets.BookShelf{}
            library_action_layer := View{
                // Keep the transparent overlay owner mounted so it
                // has a valid Area before the first menu request.
                // Only its interactive children are toggled.
                width: Fill height: Fill
                flow: Overlay
                library_action_dismiss := View{
                    visible: false
                    width: Fill height: Fill
                    // View only emits pointer actions when it has a
                    // cursor or animator. It stays behind the menu,
                    // so only genuine outside clicks reach it.
                    cursor: MouseCursor.Default
                    capture_overload: false
                }
                library_action_menu := RoundedShadowView{
                    visible: false
                    width: 238 height: Fit
                    new_batch: true
                    flow: Down spacing: 2 padding: 8
                    draw_bg.color: theme.color_bg_container
                    draw_bg.border_color: theme.color_bg_highlight_inline
                    draw_bg.border_radius: 10.0
                    draw_bg.shadow_color: #0004
                    draw_bg.shadow_radius: 12.0
                    draw_bg.shadow_offset: vec2(0, 4)
                    library_share_book := ButtonFlatter{
                        width: Fill height: 34 text: "分享"
                    }
                    library_want_to_read := ButtonFlatter{
                        width: Fill height: 34 text: "加入欲读清单"
                    }
                    Hr{}
                    library_add_collection := ButtonFlatter{
                        width: Fill height: 34 text: "添加到藏书"
                    }
                    library_mark_finished := ButtonFlatter{
                        width: Fill height: 34 text: "标记为已读完"
                    }
                    library_rename_book := ButtonFlatter{
                        width: Fill height: 34 text: "重新命名"
                    }
                    library_delete_book := ButtonFlatter{
                        width: Fill height: 34 text: "删除"
                        draw_text.color: theme.color_error
                    }
                }
            }
        }
    }

    mod.widgets.PageReadingHome = ScrollYView{
        width: Fill height: Fill flow: Down padding: 20 spacing: 20
        reading_home_title := Label{text: "阅读" draw_text.text_style.font_size: 24}
        reading_home_hint := Label{width: Fill text: "回到书中的世界" draw_text.text_style.font_size: 12}
        reading_continue_card := RoundedView{
            width: Fill height: Fit new_batch: true flow: Down spacing: 16 padding: 20
            draw_bg.color: theme.color_bg_container draw_bg.border_radius: 16.0
            reading_continue_title := Label{width: Fill height: Fit text: "从一本好书开始" draw_text.text_style.font_size: 20}
            reading_continue_hint := Label{width: Fill height: Fit text: "在书架选择一本书，开始阅读。" draw_text.text_style.font_size: 12}
            reading_continue := Button{width: Fill height: 48 text: "继续阅读" enable_long_press: true}
        }
        reading_browse := ProfileEntry{
            text: "去书架选书"
            draw_icon +: {svg: crate_resource("self:resources/icons/nav_shelf.svg")}
        }
    }

    mod.widgets.PageProfile = ScrollYView{
        width: Fill height: Fill flow: Down padding: 20 spacing: 16
        profile_title := Label{text: "我" draw_text.text_style.font_size: 24}
        profile_hint := Label{width: Fill text: "每一页，都在积累" draw_text.text_style.font_size: 12}
        profile_metrics_top := View{
            width: Fill height: Fit flow: Right spacing: 12
            profile_notes := ProfileMetric{metric_content +: {metric_heading +: {
                metric_title.text: "笔记"
                metric_icon +: {draw_icon +: {svg: crate_resource("self:resources/icons/reader_notes.svg")}}
            }}}
            profile_reading := ProfileMetric{metric_content +: {metric_heading +: {
                metric_title.text: "在读"
                metric_icon +: {draw_icon +: {svg: crate_resource("self:resources/icons/nav_reading.svg")}}
            }}}
        }
        profile_metrics_bottom := View{
            width: Fill height: Fit flow: Right spacing: 12
            profile_completed := ProfileMetric{metric_content +: {metric_heading +: {
                metric_title.text: "读完"
                metric_icon +: {draw_icon +: {svg: crate_resource("self:resources/icons/nav_completed.svg")}}
            }}}
            profile_duration := ProfileMetric{metric_content +: {metric_heading +: {
                metric_title.text: "阅读时长"
                metric_icon +: {draw_icon +: {svg: crate_resource("self:resources/icons/nav_time.svg")}}
            }}}
        }
        profile_status := Label{width: Fill height: Fit text: "" draw_text.text_style.font_size: 10}
        profile_tools := RoundedView{
            width: Fill height: Fit flow: Down padding: 4 new_batch: true
            draw_bg.color: theme.color_bg_container draw_bg.border_radius: 12.0
            profile_chat := ProfileEntry{text: "AI 对话" draw_icon +: {svg: crate_resource("self:resources/icons/nav_chat.svg")}}
            profile_skills := ProfileEntry{text: "AI 技能" draw_icon +: {svg: crate_resource("self:resources/icons/nav_skills.svg")}}
            profile_themes := ProfileEntry{text: "主题" draw_icon +: {svg: crate_resource("self:resources/icons/nav_themes.svg")}}
            profile_settings := ProfileEntry{text: "设置" draw_icon +: {svg: crate_resource("self:resources/icons/reader_settings.svg")}}
        }
    }

    mod.widgets.PageNotes = View{
        width: Fill height: Fill flow: Down
        all_notes_status := Label{width: Fill height: Fit padding: 16 text: "正在读取笔记…" draw_text.text_style.font_size: 12}
        all_notes_list := mod.widgets.AllNotesList{}
    }
}
