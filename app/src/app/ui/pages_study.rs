//! Study & AI page layouts: vocabulary, reading statistics, AI chat, and custom skills.

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.PageVocab = View{
        width: Fill height: Fill
        flow: Down padding: 24 spacing: 12
        vocab_header := View{
            width: Fill height: Fit
            flow: Right spacing: 12
            align: Align{y: 0.5}
            vocab_title := Label{
                width: Fill height: Fit
                text: "生词本"
                draw_text.text_style: theme.font_bold{font_size: 20}
            }
            vocab_start_review := Button{text: "开始复习"}
        }
        vocab_summary := Label{
            width: Fill height: Fit
            text: "等待数据库…"
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 9
        }
        vocab_toolbar := View{
            width: Fill height: Fit
            flow: Right spacing: 8
            align: Align{y: 0.5}
            vocab_search := TextInput{
                width: Fill height: 38
                is_multiline: false
                flow: Right
                empty_text: "搜索单词、原形或释义"
            }
            vocab_filters := View{
                width: Fit height: Fit
                flow: Right spacing: 8
                vocab_filter_all := mod.widgets.AppRadioTab{
                    height: 34
                    padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
                    align: Align{x: 0.5 y: 0.5}
                    text: "全部"
                }
                vocab_filter_learning := mod.widgets.AppRadioTab{
                    height: 34
                    padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
                    align: Align{x: 0.5 y: 0.5}
                    text: "学习中"
                }
                vocab_filter_mastered := mod.widgets.AppRadioTab{
                    height: 34
                    padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
                    align: Align{x: 0.5 y: 0.5}
                    text: "已掌握"
                }
            }
        }
        vocab_filter_hint := Label{
            width: Fill height: Fit
            text: "当前筛选：全部"
            draw_text.color: theme.color_highlight
            draw_text.text_style.font_size: 8.5
        }
        vocab_review_panel := RoundedView{
            visible: false
            width: Fill height: Fit
            flow: Down spacing: 9 padding: 14
            new_batch: true
            draw_bg.color: theme.color_bg_highlight_inline
            draw_bg.border_radius: 10.0
            vocab_review_top := View{
                width: Fill height: Fit
                flow: Right spacing: 10
                align: Align{y: 0.5}
                vocab_review_progress := Label{
                    width: Fill height: Fit
                    text: ""
                    draw_text.color: theme.color_highlight
                    draw_text.text_style.font_size: 9
                }
                vocab_review_close := ButtonFlatter{text: "结束复习"}
            }
            vocab_review_word := Label{
                width: Fill height: Fit
                text: ""
                draw_text.text_style.font_size: 22
            }
            vocab_review_context := Label{
                width: Fill height: Fit
                text: ""
                draw_text.color: theme.color_label_inner_inactive
                draw_text.text_style.font_size: 10
            }
            vocab_review_gloss := Label{
                visible: false
                width: Fill height: Fit
                text: ""
                draw_text.color: theme.color_text
                draw_text.text_style.font_size: 13
            }
            vocab_review_actions := View{
                width: Fill height: Fit
                flow: Right spacing: 8
                align: Align{y: 0.5}
                vocab_review_speak := ButtonFlatter{text: "发音"}
                vocab_review_reveal := ButtonFlat{text: "显示释义"}
                vocab_review_again := ButtonFlat{
                    visible: false
                    text: "继续学习"
                }
                vocab_review_known := Button{
                    visible: false
                    text: "认识了"
                }
            }
        }
        vocab_status_hint := Label{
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
                stat_today_card := RoundedView{
                    width: Fill height: 92
                    new_batch: true
                    flow: Down spacing: 6 padding: 14
                    draw_bg.color: theme.color_bg_container
                    draw_bg.border_radius: 10.0
                    stat_today_title := Label{width: Fill text: "今日阅读" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 10}
                    stat_today := Label{width: Fill text: "0 分钟" draw_text.text_style: theme.font_bold{font_size: 21}}
                }
                stat_total_card := RoundedView{
                    width: Fill height: 92
                    new_batch: true
                    flow: Down spacing: 6 padding: 14
                    draw_bg.color: theme.color_bg_container
                    draw_bg.border_radius: 10.0
                    stat_total_title := Label{width: Fill text: "累计阅读" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 10}
                    stat_total := Label{width: Fill text: "0 分钟" draw_text.text_style: theme.font_bold{font_size: 21}}
                }
            }
            statistics_summary_bottom := View{
                width: Fill height: Fit
                flow: Right spacing: 10
                stat_days_card := RoundedView{
                    width: Fill height: 92
                    new_batch: true
                    flow: Down spacing: 6 padding: 14
                    draw_bg.color: theme.color_bg_container
                    draw_bg.border_radius: 10.0
                    stat_days_title := Label{width: Fill text: "阅读天数" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 10}
                    stat_days := Label{width: Fill text: "0 天" draw_text.text_style: theme.font_bold{font_size: 21}}
                }
                stat_books_card := RoundedView{
                    width: Fill height: 92
                    new_batch: true
                    flow: Down spacing: 6 padding: 14
                    draw_bg.color: theme.color_bg_container
                    draw_bg.border_radius: 10.0
                    stat_books_title := Label{width: Fill text: "读完书籍" draw_text.color: theme.color_label_inner_inactive draw_text.text_style.font_size: 10}
                    stat_books := Label{width: Fill text: "0 / 0" draw_text.text_style: theme.font_bold{font_size: 21}}
                }
            }
        }
        reading_chart_card := RoundedView{
            width: Fill height: Fit
            new_batch: true
            flow: Down spacing: 10 padding: 16
            draw_bg.color: theme.color_bg_container
            draw_bg.border_radius: 10.0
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
        vocab_chart_card := RoundedView{
            width: Fill height: Fit
            new_batch: true
            flow: Down spacing: 10 padding: 16
            draw_bg.color: theme.color_bg_container
            draw_bg.border_radius: 10.0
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
                padding: 10
                new_batch: true
                draw_bg.color: theme.color_bg_app
                draw_bg.border_radius: 9.0
                skill_list := mod.widgets.SkillList{}
            }
            skill_editor := RoundedView{
                width: Fill height: Fill
                flow: Down spacing: 9 padding: 14
                new_batch: true
                draw_bg.color: theme.color_bg_container
                draw_bg.border_radius: 9.0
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
