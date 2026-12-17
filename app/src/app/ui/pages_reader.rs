//! Reader page layout: chapter viewport, overlays, side panels, selection popup, word card, and toolbar.

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let WordCardAction = ButtonFlat{
        width: Fit height: 30
        padding: Inset{left: 10 right: 10 top: 4 bottom: 4}
        spacing: 5
        icon_walk: Walk{width: 14 height: 14}
        draw_text.text_style.font_size: 11
        draw_bg.border_radius: 8.0
    }
    let WordCardSenseRow = View{
        visible: false
        width: Fill height: Fit
        flow: Right spacing: 4
        align: Align{y: 0.0}
        num := Label{
            width: 18
            padding: 0.
            text: ""
            draw_text.text_style.font_size: 11.5
        }
        meaning := Label{
            width: Fill
            padding: 0.
            text: ""
            flow: Flow.Right{wrap: true}
            draw_text.text_style.font_size: 11.5
        }
    }
    let WordCardArrow = View{
        width: 24 height: 13
        show_bg: true
        draw_bg +: {
            color: theme.color_bg_container
            border_color: theme.color_bg_highlight_inline
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.move_to(0.0, 13.0)
                sdf.line_to(12.0, 1.0)
                sdf.line_to(24.0, 13.0)
                sdf.close_path()
                sdf.fill(self.color)
                sdf.move_to(0.0, 13.0)
                sdf.line_to(12.0, 1.0)
                sdf.line_to(24.0, 13.0)
                sdf.stroke(self.border_color, 1.0)
                return sdf.result
            }
        }
    }

    mod.widgets.PageReader = SolidView{
        width: Fill height: Fill
        flow: Overlay
        draw_bg.color: #xf7f4ea
        reader_body := SolidView{
            width: Fill height: Fill
            flow: Overlay
            draw_bg.color: #xf7f4ea
            reader_columns := View{
                width: Fill height: Fill
                flow: Right
                reader_surface := SolidView{
                    width: Fill height: Fill
                    new_batch: true
                    flow: Down
                    draw_bg.color: #xf7f4ea
                    chapter_list := mod.widgets.ChapterList{}
                    reader_open_state := View{
                        visible: false
                        width: Fill height: Fill
                        align: Center
                        padding: 24
                        reader_open_message := Label{
                            width: Fill height: Fit
                            text: ""
                            draw_text.color: theme.color_label_inner_inactive
                        }
                    }
                    reader_footer := View{
                        width: Fill height: 48
                        flow: Down
                        reader_page_center_layer := View{
                            width: Fill height: 24
                            flow: Right
                            reader_page_first := View{
                                width: Fill height: Fill align: Center
                                reader_page_indicator := mod.widgets.ReaderPageIndicator{}
                            }
                            reader_page_second := View{
                                visible: false
                                width: Fill height: Fill align: Center
                                reader_page_indicator_second := mod.widgets.ReaderPageIndicator{}
                            }
                        }
                        reader_page_right_layer := View{
                            width: Fill height: Fill
                            flow: Right
                            align: Align{y: 0.5}
                            padding: Inset{left: 18 right: 18}
                            status := Label{
                                width: Fill height: Fit
                                text: ""
                                draw_text.color: theme.color_label_inner_inactive
                                draw_text.text_style.font_size: 8.5
                            }
                            chapter_pos := Label{
                                width: Fit height: Fit
                                text: ""
                                draw_text.color: theme.color_label_inner_inactive
                                draw_text.text_style.font_size: 8.5
                            }
                            // The desktop status fills this row, but
                            // is hidden on mobile. Keep a mobile spacer
                            // so remaining pages stays at the right edge.
                            reader_footer_spacer := View{
                                visible: false
                                width: Fill height: Fill
                            }
                            reader_pages_left := Label{
                                width: Fit height: Fit
                                text: ""
                                draw_text.color: theme.color_label_inner_inactive
                                draw_text.text_style.font_size: 8.5
                            }
                        }
                    }
                }
                reader_ai_panel := SolidView{
                visible: false
                width: 360 height: Fill
                new_batch: true
                flow: Down spacing: 10 padding: 12
                draw_bg.color: theme.color_bg_app
                reader_ai_header := View{
                    width: Fill height: Fit
                    flow: Right spacing: 8
                    align: Align{y: 0.5}
                    reader_ai_title := Label{
                        width: Fill
                        text: "阅读 AI"
                        draw_text.text_style.font_size: 14
                    }
                    reader_ai_close := ButtonFlatter{text: "关闭"}
                }
                reader_chat_status := Label{
                    width: Fill height: Fit
                    text: "选择文字后点“问 AI”，或在下方直接提问"
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 9
                }
                reader_chat_list := mod.widgets.ChatList{
                    reader_style: true
                    list +: {
                        padding: Inset{left: 4 right: 4 top: 12 bottom: 12}
                    }
                }
                reader_ai_composer := View{
                    width: Fill height: Fit
                    flow: Down spacing: 8
                    reader_chat_input := TextInput{
                        width: Fill height: 56
                        is_multiline: true
                        submit_on_enter: true
                        empty_text: "继续追问，按回车发送"
                    }
                    reader_ai_actions := View{
                        width: Fill height: Fit
                        flow: Flow.Right{wrap: true} spacing: 6
                        reader_chat_send := Button{width: 64 text: "发送"}
                        reader_chat_cancel := ButtonFlat{
                            visible: false
                            width: 64 text: "停止"
                        }
                        reader_chat_clear := ButtonFlatter{width: 72 text: "新对话"}
                    }
                }
                }
            }
            reader_panel_layer := View{
                width: Fill height: Fill
                flow: Overlay
                padding: Inset{left: 18 right: 18 top: 0 bottom: 8}
                toc_popup := View{
                    visible: false
                    width: 320 height: Fill
                    flow: Down
                    toc_arrow_row := View{
                        width: Fill height: 10
                        flow: Right
                        padding: Inset{left: 123}
                        toc_arrow := ReaderPopoverArrow{}
                    }
                    toc_panel := RoundedShadowView{
                        width: Fill height: Fill{max: 620}
                        new_batch: true
                        flow: Down spacing: 8 padding: 12
                        draw_bg.color: theme.color_bg_container
                        draw_bg.border_radius: 12.0
                        draw_bg.shadow_color: #0003
                        draw_bg.shadow_radius: 14.0
                        draw_bg.shadow_offset: vec2(0, 5)
                        toc_header := View{
                            width: Fill height: Fit
                            flow: Right align: Align{y: 0.5}
                            toc_title := Label{
                                width: Fill text: "目录"
                                draw_text.text_style.font_size: 14
                            }
                            toc_close_btn := ButtonFlatter{text: "关闭"}
                        }
                        toc_loading := Label{
                            visible: false
                            width: Fill height: Fit
                            padding: 12
                            text: "目录加载中…"
                            draw_text.color: theme.color_label_inner_inactive
                        }
                        toc_list := mod.widgets.TocList{}
                    }
                }
                reader_bookmarks_popup := View{
                    visible: false
                    width: 340 height: Fill
                    flow: Down
                    reader_bookmarks_arrow_row := View{
                        width: Fill height: 10
                        flow: Right
                        padding: Inset{left: 154}
                        reader_bookmarks_arrow := ReaderPopoverArrow{}
                    }
                    reader_bookmarks_panel := RoundedShadowView{
                        width: Fill height: Fill{max: 620}
                        new_batch: true
                        flow: Down spacing: 8 padding: 12
                        draw_bg.color: theme.color_bg_container
                        draw_bg.border_radius: 12.0
                        draw_bg.shadow_color: #0003
                        draw_bg.shadow_radius: 14.0
                        draw_bg.shadow_offset: vec2(0, 5)
                        reader_bookmarks_header := View{
                            width: Fill height: Fit
                            flow: Right
                            align: Align{y: 0.5}
                            reader_bookmarks_title := Label{
                                width: Fill text: "Bookmarks"
                                draw_text.text_style.font_size: 14
                            }
                            reader_bookmarks_close := ButtonFlatter{text: "X"}
                        }
                        reader_bookmarks_hint := Label{
                            width: Fill height: Fit
                            text: "当前书籍还没有书签"
                            draw_text.text_style.font_size: 9
                        }
                        reader_bookmark_list := mod.widgets.ReaderJumpList{bookmarks: true}
                    }
                }
                note_popup := View{
                    visible: false
                    width: 380 height: Fill
                    flow: Down
                    note_arrow_row := View{
                        width: Fill height: 10
                        flow: Right
                        padding: Inset{left: 185}
                        note_arrow := ReaderPopoverArrow{}
                    }
                    note_panel := RoundedShadowView{
                        width: Fill height: Fill{max: 620}
                        new_batch: true
                        flow: Down spacing: 10 padding: 12
                        draw_bg.color: theme.color_bg_container
                        draw_bg.border_radius: 12.0
                        draw_bg.shadow_color: #0003
                        draw_bg.shadow_radius: 14.0
                        draw_bg.shadow_offset: vec2(0, 5)
                        note_header := View{
                            width: Fill height: Fit
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            note_panel_title := Label{
                                width: Fill
                                text: "高亮与笔记"
                                draw_text.text_style.font_size: 14
                            }
                            reader_ai_btn := ButtonFlatter{ text: "AI" }
                            note_close_btn := ButtonFlatter{ text: "关闭" }
                        }
                        note_composer := RoundedView{
                            visible: false
                            width: Fill height: Fit
                            new_batch: true
                            flow: Down spacing: 8 padding: 10
                            draw_bg.color: theme.color_bg_container
                            draw_bg.border_radius: 8.0
                            note_quote_title := Label{
                                text: "引用"
                                draw_text.color: theme.color_highlight
                                draw_text.text_style.font_size: 9
                            }
                            note_quote := TextInput{
                                width: Fill
                                height: Fit
                                is_multiline: true
                                is_read_only: true
                                draw_text.color: theme.color_text
                                draw_text.text_style.font_size: 9.5
                            }
                            note_extra := TextInput{
                                width: Fill height: 38
                                empty_text: "补充内容（可选，回车保存）"
                            }
                            note_compose_actions := View{
                                width: Fill height: Fit
                                flow: Right spacing: 8
                                align: Align{x: 1.0 y: 0.5}
                                note_cancel_btn := ButtonFlatter{ text: "取消" }
                                note_save_btn := ButtonFlat{ text: "保存" }
                            }
                        }
                        note_hint := Label{
                            width: Fill
                            text: "选中文本后可添加笔记"
                            draw_text.color: theme.color_label_inner_inactive
                            draw_text.text_style.font_size: 9
                        }
                        reader_highlights_title := Label{
                            visible: false
                            width: Fill height: Fit
                            text: "Highlights"
                            draw_text.text_style.font_size: 11
                        }
                        reader_highlight_list := mod.widgets.ReaderJumpList{
                            visible: false
                            highlights: true
                            width: Fill height: 180
                        }
                        note_empty := View{
                            visible: true
                            width: Fill height: 110
                            flow: Down spacing: 7
                            align: Center
                            note_empty_title := Label{
                                text: "还没有笔记"
                                draw_text.text_style.font_size: 12
                            }
                            note_empty_hint := Label{
                                text: "选中文本，点击「笔记」创建第一条。"
                                draw_text.color: theme.color_label_inner_inactive
                                draw_text.text_style.font_size: 8.5
                            }
                        }
                        note_list := mod.widgets.NoteList{visible: false}
                    }
                }
                reader_search_popup_slot := View{
                    visible: false
                    width: Fill height: Fill
                    flow: Overlay
                    align: Align{x: 1.0 y: 0.0}
                    reader_search_popup := View{
                        width: 340 height: Fill
                        flow: Down
                        reader_search_arrow_row := View{
                            width: Fill height: 10
                            flow: Right
                            align: Align{x: 1.0}
                            padding: Inset{right: 37}
                            reader_search_arrow := ReaderPopoverArrow{}
                        }
                        reader_search_panel := RoundedShadowView{
                            width: Fill height: Fill{max: 620}
                            new_batch: true
                            flow: Down spacing: 9 padding: 12
                            draw_bg.color: theme.color_bg_container
                            draw_bg.border_radius: 12.0
                            draw_bg.shadow_color: #0003
                            draw_bg.shadow_radius: 14.0
                            draw_bg.shadow_offset: vec2(0, 5)
                            reader_search_header := View{
                                width: Fill height: Fit
                                flow: Right
                                align: Align{y: 0.5}
                                reader_search_title := Label{
                                    width: Fill text: "Search in Book"
                                    draw_text.text_style.font_size: 14
                                }
                                reader_search_close := ButtonFlatter{text: "X"}
                            }
                            reader_search_input := TextInput{
                                width: Fill height: 40
                                empty_text: "搜索书中内容"
                            }
                            reader_search_submit := ButtonFlat{
                                width: Fill height: 36 text: "搜索"
                            }
                            reader_search_hint := Label{
                                width: Fill height: Fit
                                text: "输入关键词后按回车搜索"
                                draw_text.text_style.font_size: 9
                            }
                            reader_search_list := mod.widgets.ReaderJumpList{bookmarks: false}
                        }
                    }
                }
            }
            sel_bar := View{
                visible: false
                width: Fill height: Fill
                flow: Overlay
                selection_popup := RoundedShadowView{
                    width: 460 height: 44
                    new_batch: true padding: 6 flow: Down
                    draw_bg.color: #xfffdf8
                    draw_bg.border_color: #xddd5c7
                    draw_bg.border_size: 1.0
                    draw_bg.border_radius: 20.0
                    draw_bg.shadow_color: #0002
                    draw_bg.shadow_radius: 14.0
                    draw_bg.shadow_offset: vec2(0, 4)
                    selection_scroll := ScrollYView{
                        width: Fill height: Fill
                        scroll_bars +: {scroll_bar_y +: {draw_bg +: {
                            color: #0000 color_hover: #0000 color_drag: #0000
                            border_color: #0000 border_color_hover: #0000 border_color_drag: #0000
                            border_size: 0.0
                        }}}
                        selection_content := View{
                            width: Fill height: Fit flow: Down spacing: 4
                            selection_actions := View{
                                width: Fill height: Fit
                                flow: Right spacing: 2
                                align: Align{x: 0.5 y: 0.5}
                                ask_ai_sel_btn := mod.widgets.SelectionAction{text: "问 AI"}
                                selection_actions_divider := SolidView{width: 1 height: 20 margin: Inset{left: 4 right: 4} draw_bg.color: #xe5ddd0}
                                explain_sel_btn := mod.widgets.SelectionAction{
                                    text: "解释"
                                    draw_icon.svg: crate_resource("self:resources/icons/selection_explain.svg")
                                }
                                define_sel_btn := mod.widgets.SelectionAction{
                                    text: "释义"
                                    draw_icon.svg: crate_resource("self:resources/icons/selection_define.svg")
                                }
                                more_sel_btn := mod.widgets.SelectionAction{
                                    width: 32 text: ""
                                    draw_icon.svg: crate_resource("self:resources/icons/selection_more.svg")
                                }
                                hl_btn := mod.widgets.SelectionAction{
                                    width: 32 text: ""
                                    draw_icon.svg: crate_resource("self:resources/icons/selection_marker.svg")
                                }
                                sel_yellow := mod.widgets.SelectionSwatch{draw_bg.color: #xf2c438}
                                sel_green := mod.widgets.SelectionSwatch{draw_bg.color: #x7cc66f}
                                sel_blue := mod.widgets.SelectionSwatch{draw_bg.color: #x6aa8f0}
                                sel_pink := mod.widgets.SelectionSwatch{draw_bg.color: #xf084ac}
                                note_from_sel_btn := mod.widgets.SelectionAction{
                                    width: 32 text: ""
                                    draw_icon.svg: crate_resource("self:resources/icons/selection_pen.svg")
                                }
                            }
                            selection_ai := View{
                                visible: false width: Fill height: Fit flow: Down spacing: 5
                                View{
                                    width: Fill height: Fit flow: Right spacing: 4
                                    align: Align{y: 0.5}
                                    selection_ai_input := mod.widgets.SelectionQuestionInput{}
                                    selection_ai_web := mod.widgets.SelectionAction{
                                        width: 68 text: "Web"
                                        draw_icon.svg: crate_resource("self:resources/icons/selection_web.svg")
                                        draw_bg +: {color: #xf0e9dc color_hover: #xe6ddcd color_down: #xdcd1be color_focus: #xe6ddcd}
                                        draw_text +: {color: #x2b2925 color_hover: #x1d1b18 color_down: #x1d1b18 color_focus: #x1d1b18}
                                        draw_icon +: {color: #x6b6358 color_hover: #x2b2925 color_down: #x2b2925 color_focus: #x2b2925}
                                    }
                                    selection_ai_send := mod.widgets.SelectionAction{
                                        width: 32 text: ""
                                        draw_bg +: {color: #x9c5039 color_hover: #x86422d color_down: #x733725 color_focus: #x86422d}
                                        draw_icon +: {svg: crate_resource("self:resources/icons/selection_send.svg") color: #xfffdf8 color_hover: #xfffdf8 color_down: #xfffdf8 color_focus: #xfffdf8}
                                    }
                                }
                                SolidView{width: Fill height: 1 draw_bg.color: #xe5ddd0}
                                selection_ai_suggestions := View{
                                    width: Fill height: Fit
                                    flow: Flow.Right{wrap: true} spacing: 2
                                    selection_ai_why := mod.widgets.SelectionAction{text: "为什么用这个词？" draw_bg.color: #xf3ece0}
                                    selection_ai_origin := mod.widgets.SelectionAction{text: "这个词源自哪里？"}
                                    selection_ai_example := mod.widgets.SelectionAction{text: "用它造个句子"}
                                    selection_ai_back := mod.widgets.SelectionAction{text: "返回"}
                                }
                            }
                            sel_hint := Label{
                                visible: false width: Fill height: Fit text: ""
                                margin: Inset{left: 10 right: 10 bottom: 4}
                                draw_text.color: #x7a7165
                                draw_text.text_style.font_size: 10
                            }
                        }
                    }
                }
                selection_pointer := View{
                    width: 18 height: 9 show_bg: true new_batch: true
                    draw_bg +: {
                        color: #xfffdf8
                        border_color: #xddd5c7
                        pixel: fn() {
                            let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                            sdf.move_to(0.5, 0.0)
                            sdf.line_to(17.5, 0.0)
                            sdf.line_to(9.0, 8.0)
                            sdf.close_path()
                            sdf.fill(self.color)
                            sdf.move_to(0.5, 0.0)
                            sdf.line_to(9.0, 8.0)
                            sdf.line_to(17.5, 0.0)
                            sdf.stroke(self.border_color, 1.0)
                            return sdf.result
                        }
                    }
                }
                selection_more := RoundedShadowView{
                    visible: false width: 288 height: 360
                    new_batch: true padding: 6 flow: Down
                    draw_bg.color: #xfffdf8
                    draw_bg.border_color: #xddd5c7
                    draw_bg.border_size: 1.0
                    draw_bg.border_radius: 12.0
                    draw_bg.shadow_color: #0002
                    draw_bg.shadow_radius: 14.0
                    draw_bg.shadow_offset: vec2(0, 4)
                    selection_more_scroll := ScrollYView{
                        width: Fill height: Fill
                        scroll_bars +: {scroll_bar_y +: {draw_bg +: {
                            color: #0000 color_hover: #0000 color_drag: #0000
                            border_color: #0000 border_color_hover: #0000 border_color_drag: #0000
                            border_size: 0.0
                        }}}
                        selection_more_content := View{
                            width: Fill height: Fit flow: Down spacing: 2
                            selection_more_define := mod.widgets.SelectionMenuItem{
                                content.icon.draw_icon.svg: crate_resource("self:resources/icons/selection_define.svg")
                            }
                            selection_more_fact := mod.widgets.SelectionMenuItem{
                                content.icon.draw_icon.svg: crate_resource("self:resources/icons/selection_fact.svg")
                            }
                            selection_more_related := mod.widgets.SelectionMenuItem{
                                content.icon.draw_icon.svg: crate_resource("self:resources/icons/selection_related.svg")
                            }
                            selection_more_counter := mod.widgets.SelectionMenuItem{
                                content.icon.draw_icon.svg: crate_resource("self:resources/icons/selection_counter.svg")
                            }
                            SolidView{width: Fill height: 1 margin: Inset{left: 10 right: 10 top: 4 bottom: 4} draw_bg.color: #xe5ddd0}
                            selection_more_quote := mod.widgets.SelectionMenuItem{
                                content.icon.draw_icon.svg: crate_resource("self:resources/icons/selection_quote.svg")
                            }
                            selection_more_utilities := View{
                                width: Fill height: Fit
                                flow: Flow.Right{wrap: true} spacing: 1
                                copy_sel_btn := mod.widgets.SelectionAction{text: "复制"}
                                vocab_from_sel_btn := mod.widgets.SelectionAction{text: "生词"}
                                translate_sel_btn := mod.widgets.SelectionAction{text: "翻译"}
                                speak_sel_btn := mod.widgets.SelectionAction{text: "发音"}
                                remove_hl_sel_btn := mod.widgets.SelectionAction{text: "移除高亮"}
                                sel_close_btn := mod.widgets.SelectionAction{text: "关闭"}
                            }
                        }
                    }
                }
            }
            word_card_layer := View{
                // Keep the transparent owner in the draw tree so its
                // Area can schedule the very first popup frame. Only
                // the card itself is toggled and receives pointer hits.
                width: Fill height: Fill
                flow: Overlay
                word_card := RoundedShadowView{
                    visible: false
                    width: 480 height: 260
                    new_batch: true
                    flow: Down
                    draw_bg.color: theme.color_bg_container
                    draw_bg.border_color: theme.color_bg_highlight_inline
                    draw_bg.border_radius: 14.0
                    draw_bg.shadow_color: #0002
                    draw_bg.shadow_radius: 20.0
                    draw_bg.shadow_offset: vec2(0, 6)
                    card_head := View{
                        width: Fill height: Fit
                        padding: Inset{left: 18 right: 12 top: 12 bottom: 6}
                        flow: Down spacing: 3
                        View{
                            width: Fill height: Fit
                            spacing: 8 align: Align{y: 0.5}
                            card_word := Label{
                                width: Fit{max: FitBound.Abs(260)} text: ""
                                max_lines: 2 text_overflow: Ellipsis
                                draw_text.text_style: theme.font_bold{font_size: 22}
                            }
                            card_speak_btn := ButtonFlatter{
                                width: 32 height: 32 text: ""
                                icon_walk: Walk{width: 17 height: 17}
                                draw_icon.svg: crate_resource("self:resources/icons/word_speak.svg")
                            }
                            card_accent_btn := ButtonFlatter{
                                width: Fit height: 24
                                padding: Inset{left: 6 right: 6 top: 0 bottom: 0}
                                margin: 0
                                align: Align{x: 0.5 y: 0.5}
                                draw_text.text_style.font_size: 10
                                text: "美音"
                            }
                            card_pos_badge := RoundedView{
                                visible: false
                                width: Fit height: Fit
                                padding: Inset{left: 8 right: 8 top: 3 bottom: 3}
                                new_batch: true
                                draw_bg.color: #x397cf015
                                draw_bg.border_radius: 6.0
                                card_pos := Label{
                                    width: Fit{max: FitBound.Abs(88)}
                                    max_lines: 1 text_overflow: Ellipsis
                                    text: "" draw_text.color: #x397cf0
                                    draw_text.text_style.font_size: 10.5
                                }
                            }
                            Filler{}
                            close_card_btn := ButtonFlatter{
                                width: 32 height: 32 text: ""
                                icon_walk: Walk{width: 17 height: 17}
                                draw_icon.svg: crate_resource("self:resources/icons/word_close.svg")
                            }
                        }
                        card_phonetic := Label{
                            visible: false
                            width: Fill text: ""
                            draw_text.color: theme.color_label_inner_inactive
                            draw_text.text_style.font_size: 11.5
                        }
                    }
                    card_body := ScrollYView{
                        width: Fill height: Fill
                        new_batch: true
                        flow: Down spacing: 8
                        padding: Inset{left: 18 right: 18 top: 4 bottom: 10}
                        scroll_bars +: {scroll_bar_y +: {
                            bar_size: 8.0
                            bar_side_margin: 8.0
                            min_handle_size: 20.0
                            draw_bg +: {
                                size: 3.5
                                border_radius: 1.75
                                border_size: 0.0
                                color: theme.color_bevel
                                color_hover: theme.color_text_meta
                                color_drag: theme.color_text
                                border_color: #0000
                                border_color_hover: #0000
                                border_color_drag: #0000
                                pixel: fn() {
                                    let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                                    let max_len = min(self.rect_size.y * 0.42, 48.0)
                                    let min_len = min(self.rect_size.y, 18.0)
                                    let handle_len = clamp(
                                        self.rect_size.y * self.norm_handle,
                                        min_len,
                                        max(min_len, max_len)
                                    )
                                    let progress = clamp(
                                        self.norm_scroll / max(1.0 - self.norm_handle, 0.0001),
                                        0.0,
                                        1.0
                                    )
                                    let top = (self.rect_size.y - handle_len) * progress
                                    sdf.box(
                                        2.0
                                        top
                                        self.size
                                        handle_len
                                        self.border_radius
                                    )
                                    sdf.fill(mix(
                                        self.color
                                        mix(
                                            self.color_hover
                                            self.color_drag
                                            self.drag
                                        )
                                        self.hover
                                    ))
                                    return sdf.result * self.opacity
                                }
                            }
                        }}
                        card_gloss := View{
                            width: Fill height: Fit
                            flow: Down spacing: 10
                            card_gloss_row_0 := WordCardSenseRow{}
                            card_gloss_row_1 := WordCardSenseRow{}
                            card_gloss_row_2 := WordCardSenseRow{}
                            card_gloss_row_3 := WordCardSenseRow{}
                            card_gloss_row_4 := WordCardSenseRow{}
                            card_gloss_row_5 := WordCardSenseRow{}
                            card_gloss_row_6 := WordCardSenseRow{}
                            card_gloss_row_7 := WordCardSenseRow{}
                        }
                        card_context_group := View{
                            visible: false
                            width: Fill height: Fit
                            flow: Down spacing: 3
                            card_context_header := View{
                                width: Fill height: Fit
                                flow: Right spacing: 6
                                align: Align{y: 0.5}
                                card_context_title := Label{
                                    width: Fill height: Fit
                                    text: "书中原句"
                                    draw_text.color: theme.color_label_inner_inactive
                                    draw_text.text_style.font_size: 9
                                }
                                card_speak_context_btn := ButtonFlatter{
                                    width: Fit height: 22
                                    padding: Inset{left: 6 right: 6 top: 0 bottom: 0}
                                    margin: 0
                                    spacing: 3
                                    icon_walk: Walk{width: 12 height: 12}
                                    draw_icon.svg: crate_resource("self:resources/icons/word_speak.svg")
                                    draw_text.text_style.font_size: 9.5
                                    text: "朗读原句"
                                }
                            }
                            card_context := Label{
                                width: Fill text: ""
                                flow: Flow.Right{wrap: true}
                                draw_text.color: theme.color_label_inner_inactive
                                draw_text.text_style.font_size: 10.5
                            }
                        }
                    }
                    card_divider := SolidView{
                        width: Fill height: 1
                        draw_bg.color: theme.color_bg_highlight_inline
                    }
                    card_foot := View{
                        width: Fill height: Fit
                        padding: Inset{left: 14 right: 14 top: 8 bottom: 9}
                        flow: Down spacing: 6
                        card_actions := View{
                            width: Fill height: Fit
                            flow: Right spacing: 6
                            align: Align{y: 0.5}
                            know_btn := WordCardAction{text: "标为已认识"}
                            add_vocab_btn := WordCardAction{
                                text: "加入生词本"
                                draw_icon.svg: crate_resource("self:resources/icons/reader_notes.svg")
                            }
                            card_dictionary_btn := WordCardAction{
                                text: "在词典中查看"
                                draw_icon.svg: crate_resource("self:resources/icons/reader_search.svg")
                            }
                            card_copy_btn := WordCardAction{
                                text: "复制单词"
                                draw_icon.svg: crate_resource("self:resources/icons/selection_quote.svg")
                            }
                            card_copied_btn := WordCardAction{
                                visible: false
                                text: "复制单词"
                                draw_icon.svg: crate_resource("self:resources/icons/word_copied.svg")
                            }
                        }
                        card_hint := Label{
                            visible: false
                            width: Fill text: ""
                            flow: Flow.Right{wrap: true}
                            draw_text.color: theme.color_label_inner_inactive
                            draw_text.text_style.font_size: 9
                        }
                    }
                }
                word_card_arrow := WordCardArrow{visible: false}
                word_card_arrow_bottom := WordCardArrow{
                    visible: false
                    draw_bg.pixel: fn() {
                        let sdf = Sdf2d.viewport(vec2(self.pos.x, 1.0 - self.pos.y) * self.rect_size)
                        sdf.move_to(0.0, 13.0)
                        sdf.line_to(12.0, 1.0)
                        sdf.line_to(24.0, 13.0)
                        sdf.close_path()
                        sdf.fill(self.color)
                        sdf.move_to(0.0, 13.0)
                        sdf.line_to(12.0, 1.0)
                        sdf.line_to(24.0, 13.0)
                        sdf.stroke(self.border_color, 1.0)
                        return sdf.result
                    }
                }
            }
        }
        header := SolidView{
            width: Fill height: 54
            padding: Inset{left: 18 right: 18 top: 6 bottom: 6}
            flow: Down
            align: Align{ y: 0.5 }
            draw_bg.color: #xf0ecdf
            mobile_reader_title := Label{
                visible: false
                width: Fill height: 32
                padding: 0
                flow: Right{wrap: true}
                align: Align{y: 0.5}
                max_lines: 1
                text_overflow: Ellipsis
                text: "阅读"
                draw_text +: {
                    text_style.font_size: 14
                }
            }
            reader_toolbar_row := View{
                width: Fill height: Fill
                flow: Right align: Align{y: 0.5}
                reader_toolbar_left := View{
                    width: 180 height: Fit
                    flow: Right spacing: 3 align: Align{y: 0.5}
                    reader_toolbar_left_buttons := View{
                        visible: false
                        width: Fit height: Fit
                        flow: Right spacing: 3 align: Align{y: 0.5}
                        reader_back_btn := ButtonFlatterIcon{
                            width: 36 height: 36 padding: 0 margin: 0 icon_walk: Walk{width: 16 height: 16}
                            draw_bg +: {border_size: 0.0 border_radius: 4.0}
                            draw_icon +: {svg: crate_resource("self:resources/icons/reader_back.svg")}
                        }
                        reader_back_divider := SolidView{
                            width: 1 height: 15
                            margin: Inset{left: 4 right: 4}
                            draw_bg.color: #xd5cdbd99
                        }
                        toc_btn := ButtonFlatterIcon{
                            width: 36 height: 36 padding: 0 margin: 0 icon_walk: Walk{width: 16 height: 16}
                            draw_bg +: {border_size: 0.0 border_radius: 4.0}
                            draw_icon +: {svg: crate_resource("self:resources/icons/reader_contents.svg")}
                        }
                        reader_bookmarks_btn := ButtonFlatterIcon{
                            width: 36 height: 36 padding: 0 margin: 0 icon_walk: Walk{width: 16 height: 16}
                            draw_bg +: {border_size: 0.0 border_radius: 4.0}
                            draw_icon +: {svg: crate_resource("self:resources/icons/reader_bookmarks.svg")}
                        }
                        notes_btn := ButtonFlatterIcon{
                            width: 36 height: 36 padding: 0 margin: 0 icon_walk: Walk{width: 16 height: 16}
                            draw_bg +: {border_size: 0.0 border_radius: 4.0}
                            draw_icon +: {svg: crate_resource("self:resources/icons/reader_notes.svg")}
                        }
                    }
                }
                reader_title_slot := View{
                    width: Fill height: Fit
                    align: Center
                    title := Label{
                        text: "阅读"
                        draw_text.text_style.font_size: 14
                    }
                }
                reader_toolbar_right := View{
                    width: 180 height: Fit
                    flow: Right spacing: 3
                    align: Align{x: 1.0 y: 0.5}
                    reader_toolbar_right_buttons := View{
                        visible: false
                        width: Fit height: Fit
                        flow: Right spacing: 3 align: Align{y: 0.5}
                        reader_appearance_btn := ButtonFlatter{
                            width: 36 height: 36 padding: 0 margin: 0 text: "aA"
                            draw_bg +: {border_size: 0.0 border_radius: 4.0}
                            draw_text.text_style.font_size: 13.5
                        }
                        reader_search_btn := ButtonFlatterIcon{
                            width: 36 height: 36 padding: 0 margin: 0 icon_walk: Walk{width: 16 height: 16}
                            draw_bg +: {border_size: 0.0 border_radius: 4.0}
                            draw_icon +: {svg: crate_resource("self:resources/icons/reader_search.svg")}
                        }
                        reader_bookmark_btn := ButtonFlatterIcon{
                            width: 36 height: 36 padding: 0 margin: 0 icon_walk: Walk{width: 16 height: 16}
                            draw_bg +: {border_size: 0.0 border_radius: 4.0}
                            draw_icon +: {svg: crate_resource("self:resources/icons/reader_bookmark.svg")}
                        }
                        reader_bookmark_filled_btn := ButtonFlatterIcon{
                            visible: false
                            width: 36 height: 36 padding: 0 margin: 0 icon_walk: Walk{width: 16 height: 16}
                            draw_bg +: {border_size: 0.0 border_radius: 4.0}
                            draw_icon +: {svg: crate_resource("self:resources/icons/reader_bookmark_filled.svg")}
                        }
                    }
                }
            }
        }
    }
}
