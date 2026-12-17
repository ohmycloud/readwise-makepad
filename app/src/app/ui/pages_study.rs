//! Study & AI page layouts: vocabulary, reading statistics, AI chat, and custom skills.

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.PageVocab = View{
        width: Fill height: Fill
        flow: Down padding: 24 spacing: 10
        vocab_header := View{
            width: Fill height: Fit
            flow: Right spacing: 10
            align: Align{y: 0.5}
            vocab_title := Label{
                width: Fill height: Fit
                text: "生词本"
                draw_text.text_style: theme.font_bold{font_size: 20}
            }
            vocab_accent_toggle := ButtonFlat{
                height: 32
                padding: Inset{left: 10 right: 10 top: 0 bottom: 0}
                margin: 0
                align: Align{x: 0.5 y: 0.5}
                draw_bg.border_radius: 4.0
                draw_text.text_style.font_size: 11
                text: "美音"
            }
            vocab_start_review := Button{
                height: 34
                padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                draw_bg.border_radius: 4.0
                text: "开始复习"
            }
        }
        vocab_summary := Label{
            width: Fill height: Fit
            text: "等待数据库…"
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 9
        }
        vocab_toolbar := View{
            width: Fill height: Fit
            flow: Flow.Right{wrap: true row_align: RowAlign.Center}
            spacing: 8
            wrap_spacing: 8
            align: Align{y: 0.5}
            vocab_search := TextInput{
                width: Fill{min: 180} height: 36
                is_multiline: false
                flow: Right
                empty_text: "搜索单词、原形或释义"
            }
            vocab_filters := mod.widgets.QuietTabStrip{
                vocab_filter_all := mod.widgets.AppRadioTab{
                    height: 28
                    padding: Inset{left: 11 right: 11 top: 0 bottom: 0}
                    align: Align{x: 0.5 y: 0.5}
                    text: "全部"
                }
                vocab_filter_due := mod.widgets.AppRadioTab{
                    height: 28
                    padding: Inset{left: 11 right: 11 top: 0 bottom: 0}
                    align: Align{x: 0.5 y: 0.5}
                    text: "待复习"
                }
                vocab_filter_learning := mod.widgets.AppRadioTab{
                    height: 28
                    padding: Inset{left: 11 right: 11 top: 0 bottom: 0}
                    align: Align{x: 0.5 y: 0.5}
                    text: "学习中"
                }
                vocab_filter_mastered := mod.widgets.AppRadioTab{
                    height: 28
                    padding: Inset{left: 11 right: 11 top: 0 bottom: 0}
                    align: Align{x: 0.5 y: 0.5}
                    text: "已掌握"
                }
            }
        }
        vocab_status_hint := Label{
            visible: false
            width: Fill height: Fit
            text: ""
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 9
        }
        vocab_empty := View{
            width: Fill height: 120
            visible: true
            flow: Down spacing: 7
            align: Center
            vocab_empty_title := Label{
                width: Fit height: Fit
                text: "生词本为空"
                draw_text.text_style.font_size: 13
            }
            vocab_empty_hint := Label{
                width: Fit height: Fit
                text: "去阅读页选择一个英文单词加入生词本。"
                draw_text.color: theme.color_label_inner_inactive
                draw_text.text_style.font_size: 9
            }
        }
        vocab_list := mod.widgets.VocabList{visible: false}
    }

    mod.widgets.VocabReviewStage = SolidView{
        visible: false
        width: Fill height: Fill
        new_batch: true
        flow: Down
        draw_bg.color: theme.color_bg_app

        vocab_review_topbar := View{
            width: Fill height: Fit
            flow: Down spacing: 8
            padding: Inset{left: 24 right: 24 top: 18 bottom: 10}

            vocab_review_topbar_main := View{
                width: Fill height: Fit
                flow: Right spacing: 12
                align: Align{y: 0.5}

                vocab_review_close := ButtonFlatter{
                    height: 30
                    padding: Inset{left: 10 right: 10 top: 0 bottom: 0}
                    margin: 0
                    draw_text.text_style.font_size: 11.5
                    text: "← 返回生词本"
                }

                vocab_review_progress_col := View{
                    width: Fill height: Fit
                    flow: Down spacing: 6
                    align: Align{x: 0.5 y: 0.5}
                    vocab_review_progress := Label{
                        width: Fit height: Fit
                        text: ""
                        draw_text.color: theme.color_label_inner_inactive
                        draw_text.text_style.font_size: 10.5
                    }
                    vocab_review_progress_bar := mod.widgets.VocabReviewProgressBar{}
                }

                vocab_review_top_filler := View{
                    visible: false
                    width: Fill height: 1
                }

                vocab_review_top_right := View{
                    width: Fit height: Fit
                    flow: Right spacing: 6
                    align: Align{y: 0.5}
                    vocab_review_accent_toggle := ButtonFlatter{
                        height: 28
                        padding: Inset{left: 9 right: 9 top: 0 bottom: 0}
                        margin: 0
                        draw_text.text_style.font_size: 10.5
                        text: "美音"
                    }
                    vocab_review_auto_speak := ButtonFlatter{
                        height: 28
                        padding: Inset{left: 9 right: 9 top: 0 bottom: 0}
                        margin: 0
                        draw_text.text_style.font_size: 10.5
                        text: "自动发音：开"
                    }
                }
            }

            vocab_review_progress_mobile := View{
                visible: false
                width: Fill height: Fit
                flow: Down spacing: 5
                padding: Inset{left: 2 right: 2 top: 2 bottom: 0}
                align: Align{x: 0.5 y: 0.5}
                vocab_review_progress_m := Label{
                    width: Fit height: Fit
                    text: ""
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 10.5
                }
                vocab_review_progress_bar_m := mod.widgets.VocabReviewProgressBar{
                    width: Fill height: 4
                }
            }
        }

        vocab_review_scroll := ScrollYView{
            width: Fill height: Fill
            flow: Down
            align: Align{x: 0.5 y: 0.0}
            padding: Inset{left: 24 right: 24 top: 44 bottom: 24}
            scroll_bars +: {scroll_bar_y +: {
                bar_size: 8.0
                bar_side_margin: 4.0
                min_handle_size: 16.0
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
                        let max_len = min(self.rect_size.y * 0.30, 36.0)
                        let min_len = min(self.rect_size.y, 16.0)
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
                        sdf.box(2.0, top, self.size, handle_len, self.border_radius)
                        sdf.fill(mix(
                            self.color,
                            mix(self.color_hover, self.color_drag, self.drag),
                            self.hover
                        ))
                        return sdf.result * self.opacity
                    }
                }
            }}

            vocab_review_panel := RoundedShadowView{
                width: Fill{max: 620} height: Fit
                flow: Down spacing: 14
                padding: Inset{left: 28 right: 28 top: 26 bottom: 24}
                new_batch: true
                draw_bg.color: theme.color_bg_container
                draw_bg.border_color: theme.color_bevel
                draw_bg.border_size: 1.0
                draw_bg.border_radius: 16.0
                draw_bg.shadow_color: #0001
                draw_bg.shadow_radius: 22.0
                draw_bg.shadow_offset: vec2(0, 8)

                vocab_review_card_body := View{
                    width: Fill height: Fit
                    flow: Down spacing: 12

                    vocab_review_word_row := View{
                        width: Fill height: Fit
                        flow: Flow.Right{wrap: true row_align: RowAlign.Center}
                        spacing: 10
                        wrap_spacing: 6
                        align: Align{y: 0.5}
                        vocab_review_word := Label{
                            width: Fit height: Fit
                            text: ""
                            draw_text.text_style: theme.font_bold{font_size: 28}
                        }
                        vocab_review_phonetic := Label{
                            visible: false
                            width: Fit height: Fit
                            text: ""
                            draw_text.color: theme.color_label_inner_inactive
                            draw_text.text_style.font_size: 13
                        }
                        vocab_review_speak := ButtonFlat{
                            height: 30
                            padding: Inset{left: 10 right: 10 top: 0 bottom: 0}
                            margin: 0
                            spacing: 5
                            draw_bg.border_radius: 6.0
                            icon_walk: Walk{width: 14 height: 14}
                            draw_icon.svg: crate_resource("self:resources/icons/word_speak.svg")
                            draw_text.text_style.font_size: 11
                            text: "发音"
                        }
                    }

                    vocab_review_source_row := View{
                        visible: false
                        width: Fill height: Fit
                        flow: Right spacing: 8
                        align: Align{y: 0.5}
                        vocab_review_book_source := Label{
                            width: Fill height: Fit
                            max_lines: 1 text_overflow: Ellipsis
                            text: ""
                            draw_text.color: theme.color_label_inner_inactive
                            draw_text.text_style.font_size: 10.5
                        }
                        vocab_review_open_book := ButtonFlatter{
                            height: 26
                            padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                            margin: 0
                            draw_text.text_style.font_size: 10.5
                            text: "打开原书"
                        }
                    }

                    vocab_review_context_box := RoundedView{
                        visible: false
                        width: Fill height: Fit
                        flow: Down spacing: 8
                        padding: Inset{left: 15 right: 15 top: 13 bottom: 11}
                        draw_bg.color: theme.color_bg_app
                        draw_bg.border_color: theme.color_bevel
                        draw_bg.border_size: 1.0
                        draw_bg.border_radius: 10.0
                        vocab_review_context := Label{
                            width: Fill height: Fit
                            flow: Flow.Right{wrap: true}
                            text: ""
                            draw_text.color: theme.color_text
                            draw_text.text_style.font_size: 13.5
                        }
                        vocab_review_context_bar := View{
                            width: Fill height: Fit
                            flow: Right spacing: 6
                            align: Align{x: 1.0 y: 0.5}
                            vocab_review_speak_sentence := ButtonFlatter{
                                visible: false
                                height: 26
                                padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                                margin: 0
                                spacing: 4
                                icon_walk: Walk{width: 13 height: 13}
                                draw_icon.svg: crate_resource("self:resources/icons/word_speak.svg")
                                draw_text.text_style.font_size: 10.5
                                text: "朗读原句"
                            }
                        }
                    }

                    vocab_review_answer_box := mod.widgets.VocabGlossVeil{
                        vocab_review_gloss_scroll := ScrollYView{
                            width: Fill height: Fill
                            flow: Down
                            padding: Inset{right: 8}
                            scroll_bars +: {scroll_bar_y +: {
                                bar_size: 7.0
                                bar_side_margin: 2.0
                                min_handle_size: 14.0
                                draw_bg +: {
                                    size: 3.0
                                    border_radius: 1.5
                                    border_size: 0.0
                                    color: theme.color_bevel
                                    color_hover: theme.color_text_meta
                                    color_drag: theme.color_text
                                    border_color: #0000
                                    border_color_hover: #0000
                                    border_color_drag: #0000
                                    pixel: fn() {
                                        let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                                        let max_len = min(self.rect_size.y * 0.34, 28.0)
                                        let min_len = min(self.rect_size.y, 14.0)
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
                                        sdf.box(2.0, top, self.size, handle_len, self.border_radius)
                                        sdf.fill(mix(
                                            self.color,
                                            mix(self.color_hover, self.color_drag, self.drag),
                                            self.hover
                                        ))
                                        return sdf.result * self.opacity
                                    }
                                }
                            }}
                            vocab_review_gloss := Label{
                                width: Fill height: Fit
                                flow: Flow.Right{wrap: true}
                                text: ""
                                draw_text.color: theme.color_text
                                draw_text.text_style.font_size: 14.5
                            }
                        }
                    }

                    vocab_review_actions := View{
                        width: Fill height: Fit{min: 42}
                        flow: Right
                        spacing: 9
                        padding: Inset{top: 4}
                        align: Align{x: 0.5 y: 0.5}
                        vocab_review_reveal := Button{
                            width: Fit height: 38
                            padding: Inset{left: 24 right: 24 top: 0 bottom: 0}
                            margin: 0 spacing: 0
                            icon_walk: Walk{width: 0 height: 0}
                            align: Align{x: 0.5 y: 0.5}
                            draw_bg.border_radius: 7.0
                            text: "显示释义"
                        }
                        vocab_review_again := ButtonFlat{
                            visible: false
                            width: Fill height: 38
                            padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                            margin: 0 spacing: 0
                            icon_walk: Walk{width: 0 height: 0}
                            align: Align{x: 0.5 y: 0.5}
                            draw_bg.border_radius: 7.0
                            text: "忘了"
                        }
                        vocab_review_hard := ButtonFlat{
                            visible: false
                            width: Fill height: 38
                            padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                            margin: 0 spacing: 0
                            icon_walk: Walk{width: 0 height: 0}
                            align: Align{x: 0.5 y: 0.5}
                            draw_bg.border_radius: 7.0
                            text: "模糊"
                        }
                        vocab_review_good := Button{
                            visible: false
                            width: Fill height: 38
                            padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                            margin: 0 spacing: 0
                            icon_walk: Walk{width: 0 height: 0}
                            align: Align{x: 0.5 y: 0.5}
                            draw_bg.border_radius: 7.0
                            text: "记得"
                        }
                        vocab_review_easy := ButtonFlat{
                            visible: false
                            width: Fill height: 38
                            padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                            margin: 0 spacing: 0
                            icon_walk: Walk{width: 0 height: 0}
                            align: Align{x: 0.5 y: 0.5}
                            draw_bg.border_radius: 7.0
                            text: "熟练"
                        }
                    }
                }

                vocab_review_done_box := View{
                    visible: false
                    width: Fill height: Fit
                    flow: Down spacing: 14
                    padding: Inset{top: 12 bottom: 8}
                    align: Align{x: 0.5 y: 0.5}
                    vocab_review_done_title := Label{
                        width: Fit height: Fit
                        text: "本组复习完成 ✓"
                        draw_text.text_style: theme.font_bold{font_size: 20}
                    }
                    vocab_review_done_summary := Label{
                        width: Fit height: Fit
                        text: ""
                        draw_text.color: theme.color_label_inner_inactive
                        draw_text.text_style.font_size: 12
                    }
                    vocab_review_done_actions := View{
                        width: Fit height: Fit
                        flow: Flow.Right{wrap: true row_align: RowAlign.Center}
                        spacing: 10
                        wrap_spacing: 8
                        padding: Inset{top: 6}
                        vocab_review_next_group := Button{
                            height: 38
                            padding: Inset{left: 18 right: 18 top: 0 bottom: 0}
                            draw_bg.border_radius: 7.0
                            text: "继续下一组"
                        }
                        vocab_review_done_back := ButtonFlat{
                            height: 38
                            padding: Inset{left: 16 right: 16 top: 0 bottom: 0}
                            draw_bg.border_radius: 7.0
                            text: "返回生词本"
                        }
                    }
                }
            }
        }

        vocab_review_shortcut_hint := Label{
            width: Fill height: Fit
            align: Align{x: 0.5}
            padding: Inset{left: 16 right: 16 top: 4 bottom: 16}
            text: "Space 显示释义 · 1-4 评分 · P 发音 · E 读原句 · Esc 返回生词本"
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 10.5
        }
    }

    mod.widgets.PageStatistics = ScrollYView{
        width: Fill height: Fill
        flow: Down padding: 24 spacing: 14
        statistics_header := View{
            width: Fill height: Fit
            flow: Right spacing: 10
            align: Align{y: 0.5}
            statistics_title := Label{
                width: Fill height: Fit
                text: "阅读统计"
                draw_text.text_style: theme.font_bold{font_size: 20}
            }
            statistics_refresh := ButtonFlat{text: "刷新"}
        }
        statistics_status := Label{
            width: Fill height: Fit
            text: "正在读取统计数据…"
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 10
        }
        statistics_summary := View{
            width: Fill height: Fit
            flow: Right spacing: 10
            statistics_summary_top := View{
                width: Fill height: Fit
                flow: Right spacing: 10
                stat_today_card := mod.widgets.QuietSection{
                    width: Fill height: 90
                    new_batch: true
                    flow: Down spacing: 6 padding: Inset{left: 2 right: 8 top: 14 bottom: 10}
                    stat_today_title := Label{width: Fill text: "今日阅读" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 10}
                    stat_today := Label{width: Fill text: "0 分钟" draw_text.text_style: theme.font_bold{font_size: 22}}
                }
                stat_total_card := mod.widgets.QuietSection{
                    width: Fill height: 90
                    new_batch: true
                    flow: Down spacing: 6 padding: Inset{left: 2 right: 8 top: 14 bottom: 10}
                    stat_total_title := Label{width: Fill text: "累计阅读" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 10}
                    stat_total := Label{width: Fill text: "0 分钟" draw_text.text_style: theme.font_bold{font_size: 22}}
                }
            }
            statistics_summary_bottom := View{
                width: Fill height: Fit
                flow: Right spacing: 18
                stat_days_card := mod.widgets.QuietSection{
                    width: Fill height: 90
                    new_batch: true
                    flow: Down spacing: 6 padding: Inset{left: 2 right: 8 top: 14 bottom: 10}
                    stat_days_title := Label{width: Fill text: "阅读天数" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 10}
                    stat_days := Label{width: Fill text: "0 天" draw_text.text_style: theme.font_bold{font_size: 22}}
                }
                stat_books_card := mod.widgets.QuietSection{
                    width: Fill height: 90
                    new_batch: true
                    flow: Down spacing: 6 padding: Inset{left: 2 right: 8 top: 14 bottom: 10}
                    stat_books_title := Label{width: Fill text: "读完书籍" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 10}
                    stat_books := Label{width: Fill text: "0 / 0" draw_text.text_style: theme.font_bold{font_size: 22}}
                }
            }
        }
        reading_chart_card := mod.widgets.QuietSection{
            width: Fill height: Fit
            new_batch: true
            flow: Down spacing: 10 padding: Inset{left: 2 right: 2 top: 18 bottom: 10}
            reading_chart_title := Label{width: Fill text: "最近 7 天阅读时长" draw_text.text_style: theme.font_bold{font_size: 13}}
            reading_chart_hint := Label{
                width: Fill height: Fit
                text: "每天 0 分钟"
                draw_text.color: theme.color_label_inner_inactive
                draw_text.text_style.font_size: 10
            }
            reading_chart := mod.widgets.StatsBars{}
            reading_chart_labels := View{
                width: Fill height: Fit
                flow: Right spacing: 4
                stat_day_0 := Label{width: Fill align: Align{x: 0.5} text: "" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
                stat_day_1 := Label{width: Fill align: Align{x: 0.5} text: "" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
                stat_day_2 := Label{width: Fill align: Align{x: 0.5} text: "" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
                stat_day_3 := Label{width: Fill align: Align{x: 0.5} text: "" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
                stat_day_4 := Label{width: Fill align: Align{x: 0.5} text: "" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
                stat_day_5 := Label{width: Fill align: Align{x: 0.5} text: "" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
                stat_day_6 := Label{width: Fill align: Align{x: 0.5} text: "今天" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
            }
        }
        vocab_chart_card := mod.widgets.QuietSection{
            width: Fill height: Fit
            new_batch: true
            flow: Down spacing: 10 padding: Inset{left: 2 right: 2 top: 18 bottom: 10}
            vocab_chart_title := Label{text: "词汇学习" draw_text.text_style: theme.font_bold{font_size: 13}}
            vocab_chart_hint := Label{
                width: Fill height: Fit
                text: "生词 0 · 累计复习 0 次"
                draw_text.color: theme.color_label_inner_inactive
                draw_text.text_style.font_size: 10
            }
            vocab_chart := mod.widgets.StatsBars{
                height: 150
                draw_bar.color: theme.color_chart_vocab
            }
            vocab_chart_labels := View{
                width: Fill height: Fit
                flow: Right spacing: 4
                vocab_chart_learning := Label{width: Fill align: Align{x: 0.5} text: "学习中" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
                vocab_chart_mastered := Label{width: Fill align: Align{x: 0.5} text: "已掌握" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
                vocab_chart_reviews := Label{width: Fill align: Align{x: 0.5} text: "累计复习" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 9.5}
            }
        }
    }

    mod.widgets.PageChat = View{
        width: Fill height: Fill
        flow: Down
        chat_header := View{
            width: Fill height: Fit
            flow: Down spacing: 4
            padding: Inset{left: 24 right: 24 top: 20 bottom: 8}
            chat_title := Label{ text: "AI 对话" draw_text.text_style: theme.font_bold{font_size: 20} }
            chat_status := Label{
                width: Fill
                text: "正在读取 AI 设置…"
                draw_text.color: theme.color_label_inner_inactive
                draw_text.text_style.font_size: 9
            }
            chat_skill_row := View{
                width: Fill height: Fit
                flow: Right spacing: 8
                align: Align{y: 0.5}
                chat_skill_status := Label{
                    width: Fill height: Fit
                    text: "未选择技能模板"
                    draw_text.color: theme.color_highlight
                    draw_text.text_style.font_size: 9
                }
                chat_skill_clear := ButtonFlatter{
                    visible: false
                    text: "取消模板"
                }
            }
        }
        chat_list := mod.widgets.ChatList{}
        chat_composer := View{
            width: Fill height: Fit
            flow: Right spacing: 8
            padding: Inset{left: 20 right: 20 top: 8 bottom: 18}
            align: Align{y: 0.5}
            chat_input := TextInput{
                width: Fill height: 42
                empty_text: "输入问题，按回车发送"
            }
            chat_send := Button{width: 72 height: 42 text: "发送"}
            chat_cancel := ButtonFlat{
                visible: false
                width: 72 height: 42 text: "停止"
            }
            chat_clear := ButtonFlatter{width: 72 height: 42 text: "新对话"}
        }
    }

    mod.widgets.PageSkills = View{
        width: Fill height: Fill
        flow: Down
        skills_header := View{
            width: Fill height: Fit
            flow: Right spacing: 10
            padding: Inset{left: 24 right: 24 top: 20 bottom: 8}
            align: Align{y: 0.5}
            skills_heading := View{
                width: Fill height: Fit
                flow: Down spacing: 4
                skills_title := Label{
                    text: "AI 技能"
                    draw_text.text_style: theme.font_bold{font_size: 20}
                }
                skills_status := Label{
                    width: Fill height: Fit
                    text: "正在读取技能…"
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 9
                }
            }
            skill_new := Button{text: "新建模板"}
        }
        skills_body := ScrollYView{
            width: Fill height: Fill
            flow: Right spacing: 14
            padding: Inset{left: 24 right: 24 bottom: 20}
            skills_left := RoundedView{
                width: 330 height: Fill
                padding: 12
                new_batch: true
                draw_bg.color: theme.color_bg_app
                draw_bg.border_radius: 6.5
                skill_list := mod.widgets.SkillList{}
            }
            skill_editor := RoundedView{
                width: Fill height: Fill
                flow: Down spacing: 10 padding: 18
                new_batch: true
                draw_bg.color: theme.color_bg_container
                draw_bg.border_radius: 6.5
                skill_editor_title := Label{
                    width: Fill height: Fit
                    text: "新建技能"
                    draw_text.text_style.font_size: 14
                }
                skill_name_title := Label{
                    width: Fill height: Fit
                    text: "名称"
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 9
                }
                skill_name_input := TextInput{
                    width: Fill height: 40
                    empty_text: "例如：逐句精读"
                }
                skill_active_edit := CheckBox{
                    width: Fill
                    text: "启用这个技能"
                    active: true
                }
                skill_prompt_title := Label{
                    width: Fill height: Fit
                    text: "Prompt 模板（Markdown）"
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 9
                }
                skill_content_input := TextInput{
                    width: Fill height: Fill
                    flow: Flow.Right{wrap: true}
                    is_multiline: true
                    submit_on_enter: false
                    empty_text: "写下模型执行此任务时应遵循的目标、步骤和输出格式…"
                    scroll_bar: ScrollBar{}
                }
                skill_editor_hint := Label{
                    width: Fill height: Fit
                    text: "自定义技能可用于下一次 AI 提问；启用的系统技能会自动作为全局系统提示词。"
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 8.5
                }
                skill_editor_actions := View{
                    width: Fill height: Fit
                    flow: Right spacing: 8
                    align: Align{x: 1.0 y: 0.5}
                    skill_cancel := ButtonFlat{
                        height: 32
                        padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                        align: Align{x: 0.5 y: 0.5}
                        text: "清空"
                    }
                    skill_save := Button{
                        height: 32
                        padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                        align: Align{x: 0.5 y: 0.5}
                        text: "保存"
                    }
                }
            }
        }
    }
}
