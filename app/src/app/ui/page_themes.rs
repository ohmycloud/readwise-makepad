//! Chinese Traditional Color Themes Gallery & Custom Theme Studio (`PageThemes`).

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let ThemeOptionTab = mod.widgets.AppRadioTab{
        height: Fit
        padding: Inset{left: 10 right: 10 top: 6 bottom: 6}
    }

    let ThemeColorDot = RoundedView{
        width: 11 height: 11
        draw_bg.border_radius: 5.5
        draw_bg.color: theme.color_highlight
    }

    let ThemePaletteChip = ButtonFlat{
        width: 58 height: 28
        padding: Inset{left: 4 right: 4 top: 0 bottom: 0}
        margin: 0
        align: Align{x: 0.5 y: 0.5}
        enable_long_press: true
        draw_bg.border_radius: 6.0
        draw_bg.border_size: 1.0
        draw_text.text_style.font_size: 10
        text: ""
    }

    let ThemePresetCard = View{
        width: 196 height: Fit
        flow: Down
        spacing: 4

        card_surface := View{
            width: Fill height: 114
            flow: Overlay

            card_click_btn := ButtonFlat{
                width: Fill height: Fill
                margin: 0 padding: 0
                text: ""
                enable_long_press: true
                draw_bg.border_radius: 10.0
                draw_bg.border_size: 1.5
            }

            theme_card_body := View{
                width: Fill height: Fill
                flow: Down
                padding: Inset{left: 14 right: 14 top: 11 bottom: 11}
                spacing: 8

                card_name := Label{
                    width: Fill height: Fit
                    padding: 0
                    text: "玉簪 · 宣纸"
                    draw_text.text_style: theme.font_bold{font_size: 13}
                }

                card_specimen := View{
                    width: Fill height: Fit
                    flow: Right spacing: 4
                    align: Align{y: 1.0}
                    card_sample_article_wrap := View{
                        width: Fit height: Fit
                        padding: Inset{top: 1 bottom: 1}
                        card_sample_article := Label{
                            width: Fit height: Fit
                            padding: 0
                            text: "A"
                            draw_text.text_style.font_size: 11
                        }
                    }
                    card_ruby_pair_0 := View{
                        width: Fit height: Fit
                        flow: Down spacing: 2
                        align: Align{x: 0.5}
                        card_ruby_0_bg := RoundedView{
                            width: Fit height: Fit
                            padding: Inset{left: 3 right: 3 top: 0 bottom: 0}
                            draw_bg.border_radius: 2.5
                            draw_bg.color: #0000
                            card_ruby_0 := Label{
                                width: Fit height: Fit
                                padding: 0
                                text: "静谧"
                                draw_text.text_style.font_size: 9
                            }
                        }
                        card_sample_word_0_wrap := View{
                            width: Fit height: Fit
                            padding: Inset{top: 1 bottom: 1}
                            card_sample_word_0 := Label{
                                width: Fit height: Fit
                                padding: 0
                                text: "quiet"
                                draw_text.text_style.font_size: 11
                            }
                        }
                    }
                    card_ruby_pair_1 := View{
                        width: Fit height: Fit
                        flow: Down spacing: 2
                        align: Align{x: 0.5}
                        card_ruby_1_bg := RoundedView{
                            width: Fit height: Fit
                            padding: Inset{left: 3 right: 3 top: 0 bottom: 0}
                            draw_bg.border_radius: 2.5
                            draw_bg.color: #0000
                            card_ruby_1 := Label{
                                width: Fit height: Fit
                                padding: 0
                                text: "独处"
                                draw_text.text_style.font_size: 9
                            }
                        }
                        card_sample_hl := RoundedView{
                            width: Fit height: Fit
                            padding: Inset{left: 4 right: 4 top: 1 bottom: 1}
                            draw_bg.border_radius: 3.0
                            draw_bg.color: #f3e4b2
                            card_sample_hl_text := Label{
                                width: Fit height: Fit
                                padding: 0
                                text: "solitude"
                                draw_text.text_style.font_size: 11
                            }
                        }
                    }
                }

                card_spacer := View{ width: Fill height: Fill }

                card_dots := View{
                    width: Fit height: Fit
                    flow: Right spacing: 5
                    align: Align{y: 0.5}
                    card_dot_0 := ThemeColorDot{}
                    card_dot_1 := ThemeColorDot{}
                    card_dot_2 := ThemeColorDot{}
                    card_dot_3 := ThemeColorDot{}
                }
            }
        }

        card_custom_bar := View{
            visible: false
            width: Fill height: Fit
            flow: Right spacing: 6
            padding: Inset{left: 4 right: 4}
            align: Align{x: 1.0 y: 0.5}
            card_fav_btn := ButtonFlatter{
                width: 24 height: 22
                padding: 0 margin: 0
                align: Align{x: 0.5 y: 0.5}
                enable_long_press: true
                text: "★"
                draw_text.text_style.font_size: 13
            }
            card_edit_btn := ButtonFlatter{
                width: Fit height: 22
                padding: Inset{left: 6 right: 6 top: 0 bottom: 0}
                margin: 0
                align: Align{x: 0.5 y: 0.5}
                enable_long_press: true
                text: "编辑"
                draw_text.text_style.font_size: 10
            }
        }
    }

    mod.widgets.PageThemes = ScrollYView{
        width: Fill height: Fill
        flow: Down
        padding: 24
        spacing: 14

        themes_content := View{
            width: Fill{max: 860} height: Fit
            flow: Down spacing: 14

            themes_header := View{
                width: Fill height: Fit
                flow: Flow.Right{wrap: true row_align: RowAlign.Center}
                spacing: 14
                wrap_spacing: 8
                align: Align{y: 0.5}
                themes_title := Label{
                    padding: 0
                    text: "主题"
                    draw_text.text_style: theme.font_bold{font_size: 20}
                }
                themes_filter_tabs := mod.widgets.QuietTabStrip{
                    theme_filter_all := ThemeOptionTab{ text: "全部" }
                    theme_filter_builtin := ThemeOptionTab{ text: "中国传统色" }
                    theme_filter_fav := ThemeOptionTab{ text: "我的收藏" }
                    theme_filter_custom := ThemeOptionTab{ text: "自定义" }
                }
            }

            themes_gallery_section := View{
                width: Fill height: Fit
                flow: Down spacing: 12
                padding: Inset{left: 0 right: 0 top: 4 bottom: 4}

                theme_cards_grid := View{
                    width: Fill height: Fit
                    flow: Flow.Right{wrap: true}
                    spacing: 14
                    wrap_spacing: 14
                    theme_card_0 := ThemePresetCard{}
                    theme_card_1 := ThemePresetCard{}
                    theme_card_2 := ThemePresetCard{}
                    theme_card_3 := ThemePresetCard{}
                    theme_card_4 := ThemePresetCard{}
                    theme_card_5 := ThemePresetCard{}
                    theme_card_6 := ThemePresetCard{}
                    theme_card_7 := ThemePresetCard{}
                    theme_card_8 := ThemePresetCard{}
                    theme_card_9 := ThemePresetCard{}
                    theme_card_10 := ThemePresetCard{}
                    theme_card_11 := ThemePresetCard{}
                    theme_card_12 := ThemePresetCard{ visible: false }
                    theme_card_13 := ThemePresetCard{ visible: false }
                    theme_card_14 := ThemePresetCard{ visible: false }
                    theme_card_15 := ThemePresetCard{ visible: false }
                    theme_card_16 := ThemePresetCard{ visible: false }
                    theme_card_17 := ThemePresetCard{ visible: false }
                    theme_card_18 := ThemePresetCard{ visible: false }
                    theme_card_19 := ThemePresetCard{ visible: false }
                }
            }

            themes_customizer_section := View{
                visible: false
                width: Fill height: Fit
                flow: Down spacing: 14
                padding: Inset{left: 0 right: 0 top: 4 bottom: 16}

                theme_preview_box := RoundedView{
                    width: Fill height: Fit
                    flow: Down spacing: 10
                    padding: Inset{left: 16 right: 16 top: 14 bottom: 14}
                    draw_bg.border_radius: 10.0
                    draw_bg.border_size: 1.0
                    draw_bg.color: theme.color_bg_container
                    draw_bg.border_color: theme.color_bevel

                    theme_preview_meta := Label{
                        padding: 0
                        text: "阅读效果实时预览"
                        draw_text.text_style.font_size: 9.5
                    }
                    theme_preview_text_row := View{
                        width: Fill height: Fit
                        flow: Flow.Right{wrap: true row_align: RowAlign.Bottom}
                        spacing: 5
                        wrap_spacing: 6
                        theme_preview_hl_pill := RoundedView{
                            width: Fit height: Fit
                            padding: Inset{left: 5 right: 5 top: 2 bottom: 2}
                            draw_bg.border_radius: 4.0
                            draw_bg.color: #f3e4b2
                            theme_preview_hl_text := Label{
                                padding: 0
                                text: "In the hush"
                                draw_text.text_style.font_size: 13
                            }
                        }
                        theme_preview_text_a_wrap := View{
                            width: Fit height: Fit
                            padding: Inset{top: 2 bottom: 2}
                            theme_preview_text_a := Label{
                                padding: 0
                                text: "of"
                                draw_text.text_style.font_size: 13
                            }
                        }
                        theme_preview_ruby_0 := View{
                            width: Fit height: Fit
                            flow: Down spacing: 2
                            align: Align{x: 0.5}
                            theme_preview_gloss_0_bg := RoundedView{
                                width: Fit height: Fit
                                padding: Inset{left: 3 right: 3 top: 0 bottom: 0}
                                draw_bg.border_radius: 2.5
                                draw_bg.color: #0000
                                theme_preview_gloss_0 := Label{
                                    width: Fit height: Fit
                                    padding: 0
                                    text: "宁静的"
                                    draw_text.text_style.font_size: 9.5
                                }
                            }
                            theme_preview_word_0_wrap := View{
                                width: Fit height: Fit
                                padding: Inset{top: 2 bottom: 2}
                                theme_preview_word_0 := Label{
                                    width: Fit height: Fit
                                    padding: 0
                                    text: "serene"
                                    draw_text.text_style.font_size: 13
                                }
                            }
                        }
                        theme_preview_ruby_1 := View{
                            width: Fit height: Fit
                            flow: Down spacing: 2
                            align: Align{x: 0.5}
                            theme_preview_gloss_1_bg := RoundedView{
                                width: Fit height: Fit
                                padding: Inset{left: 3 right: 3 top: 0 bottom: 0}
                                draw_bg.border_radius: 2.5
                                draw_bg.color: #0000
                                theme_preview_gloss_1 := Label{
                                    width: Fit height: Fit
                                    padding: 0
                                    text: "独处"
                                    draw_text.text_style.font_size: 9.5
                                }
                            }
                            theme_preview_word_1_wrap := View{
                                width: Fit height: Fit
                                padding: Inset{top: 2 bottom: 2}
                                theme_preview_word_1 := Label{
                                    width: Fit height: Fit
                                    padding: 0
                                    text: "solitude"
                                    draw_text.text_style.font_size: 13
                                }
                            }
                        }
                        theme_preview_text_b_wrap := View{
                            width: Fit height: Fit
                            padding: Inset{top: 2 bottom: 2}
                            theme_preview_text_b := Label{
                                padding: 0
                                text: ", every"
                                draw_text.text_style.font_size: 13
                            }
                        }
                        theme_preview_ruby_2 := View{
                            width: Fit height: Fit
                            flow: Down spacing: 2
                            align: Align{x: 0.5}
                            theme_preview_gloss_2_bg := RoundedView{
                                width: Fit height: Fit
                                padding: Inset{left: 3 right: 3 top: 0 bottom: 0}
                                draw_bg.border_radius: 2.5
                                draw_bg.color: #0000
                                theme_preview_gloss_2 := Label{
                                    width: Fit height: Fit
                                    padding: 0
                                    text: "批注的"
                                    draw_text.text_style.font_size: 9.5
                                }
                            }
                            theme_preview_word_2_wrap := View{
                                width: Fit height: Fit
                                padding: Inset{top: 2 bottom: 2}
                                theme_preview_word_2 := Label{
                                    width: Fit height: Fit
                                    padding: 0
                                    text: "annotated"
                                    draw_text.text_style.font_size: 13
                                }
                            }
                        }
                        theme_preview_text_mid_wrap := View{
                            width: Fit height: Fit
                            padding: Inset{top: 2 bottom: 2}
                            theme_preview_text_mid := Label{
                                padding: 0
                                text: "word"
                                draw_text.text_style.font_size: 13
                            }
                        }
                        theme_preview_sel_pill := RoundedView{
                            width: Fit height: Fit
                            padding: Inset{left: 5 right: 5 top: 2 bottom: 2}
                            draw_bg.border_radius: 4.0
                            draw_bg.color: #d6ddd8
                            theme_preview_sel_text := Label{
                                padding: 0
                                text: "rests softly"
                                draw_text.text_style.font_size: 13
                            }
                        }
                        theme_preview_text_c_wrap := View{
                            width: Fit height: Fit
                            padding: Inset{top: 2 bottom: 2}
                            theme_preview_text_c := Label{
                                padding: 0
                                text: "on paper."
                                draw_text.text_style.font_size: 13
                            }
                        }
                    }
                    theme_preview_footer := View{
                        width: Fill height: Fit
                        flow: Flow.Right{wrap: true row_align: RowAlign.Center}
                        spacing: 8
                        wrap_spacing: 6
                        align: Align{y: 0.5}
                        theme_preview_accent_pill := RoundedView{
                            width: Fit height: Fit
                            padding: Inset{left: 9 right: 9 top: 3 bottom: 3}
                            draw_bg.border_radius: 4.0
                            draw_bg.color: theme.color_highlight
                            theme_preview_accent_label := Label{
                                padding: 0
                                text: "强调主色 · Accent"
                                draw_text.text_style.font_size: 10
                            }
                        }
                        theme_preview_hex_summary := Label{
                            width: Fill height: Fit
                            padding: 0
                            text: ""
                            draw_text.text_style.font_size: 9.5
                        }
                    }
                }

                theme_target_row := View{
                    width: Fill height: Fit
                    flow: Flow.Right{wrap: true row_align: RowAlign.Center}
                    spacing: 10
                    wrap_spacing: 6
                    align: Align{y: 0.5}
                    theme_target_label := Label{
                        padding: 0
                        text: "调整部位"
                    }
                    theme_target_tabs := View{
                        width: Fill height: Fit
                        flow: Flow.Right{wrap: true row_align: RowAlign.Center}
                        spacing: 4
                        wrap_spacing: 6
                        theme_target_surface := ThemeOptionTab{ text: "纸面底色" }
                        theme_target_text := ThemeOptionTab{ text: "正文墨色" }
                        theme_target_accent := ThemeOptionTab{ text: "强调主色" }
                        theme_target_gloss := ThemeOptionTab{ text: "注音字色" }
                        theme_target_gloss_bg := ThemeOptionTab{ text: "注音底色" }
                        theme_target_word_color := ThemeOptionTab{ text: "词字色" }
                        theme_target_hl := ThemeOptionTab{ text: "高亮底色" }
                        theme_target_sel := ThemeOptionTab{ text: "选中底色" }
                    }
                }

                theme_palette_grid := View{
                    width: Fill height: Fit
                    flow: Flow.Right{wrap: true}
                    spacing: 7
                    wrap_spacing: 8
                    theme_swatch_0 := ThemePaletteChip{}
                    theme_swatch_1 := ThemePaletteChip{}
                    theme_swatch_2 := ThemePaletteChip{}
                    theme_swatch_3 := ThemePaletteChip{}
                    theme_swatch_4 := ThemePaletteChip{}
                    theme_swatch_5 := ThemePaletteChip{}
                    theme_swatch_6 := ThemePaletteChip{}
                    theme_swatch_7 := ThemePaletteChip{}
                    theme_swatch_8 := ThemePaletteChip{}
                    theme_swatch_9 := ThemePaletteChip{}
                    theme_swatch_10 := ThemePaletteChip{}
                    theme_swatch_11 := ThemePaletteChip{}
                }

                theme_hex_row := View{
                    width: Fill height: Fit
                    flow: Flow.Right{wrap: true row_align: RowAlign.Center}
                    spacing: 10
                    wrap_spacing: 8
                    align: Align{y: 0.5}
                    theme_active_swatch := RoundedView{
                        width: 26 height: 26
                        draw_bg.border_radius: 6.0
                        draw_bg.border_size: 1.0
                        draw_bg.color: theme.color_bg_container
                        draw_bg.border_color: theme.color_bevel
                    }
                    theme_hex_label := Label{ padding: 0 text: "色值 (Hex)" }
                    theme_hex_input := TextInput{
                        width: 112 height: 32
                        empty_text: "#F7F4EA"
                    }
                    theme_hex_apply := ButtonFlat{
                        width: Fit height: 32
                        padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
                        enable_long_press: true
                        text: "应用色值"
                    }
                    theme_clear_color_btn := ButtonFlat{
                        visible: false
                        width: Fit height: 32
                        padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
                        enable_long_press: true
                        text: "默认"
                    }
                    theme_live_preview_btn := ButtonFlat{
                        width: Fit height: 32
                        padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
                        enable_long_press: true
                        text: "整页试色"
                    }
                }

                theme_rgb_panel := View{
                    width: Fill{max: 420} height: Fit
                    flow: Down spacing: 6
                    theme_rgb_r_row := View{
                        width: Fill height: Fit
                        flow: Right spacing: 10
                        align: Align{y: 0.5}
                        theme_rgb_r_label := Label{ width: 22 padding: 0 text: "R" }
                        theme_rgb_r := mod.widgets.ThemeSlider{ min: 0. max: 255. step: 1. precision: 0 }
                        theme_rgb_r_val := Label{ width: 32 padding: 0 text: "247" }
                    }
                    theme_rgb_g_row := View{
                        width: Fill height: Fit
                        flow: Right spacing: 10
                        align: Align{y: 0.5}
                        theme_rgb_g_label := Label{ width: 22 padding: 0 text: "G" }
                        theme_rgb_g := mod.widgets.ThemeSlider{ min: 0. max: 255. step: 1. precision: 0 }
                        theme_rgb_g_val := Label{ width: 32 padding: 0 text: "244" }
                    }
                    theme_rgb_b_row := View{
                        width: Fill height: Fit
                        flow: Right spacing: 10
                        align: Align{y: 0.5}
                        theme_rgb_b_label := Label{ width: 22 padding: 0 text: "B" }
                        theme_rgb_b := mod.widgets.ThemeSlider{ min: 0. max: 255. step: 1. precision: 0 }
                        theme_rgb_b_val := Label{ width: 32 padding: 0 text: "234" }
                    }
                }

                theme_save_row := View{
                    width: Fill height: Fit
                    flow: Flow.Right{wrap: true row_align: RowAlign.Center}
                    spacing: 10
                    wrap_spacing: 8
                    align: Align{y: 0.5}
                    theme_name_label := Label{ padding: 0 text: "主题名称" }
                    theme_name_input := TextInput{
                        width: Fill{min: 170 max: 260} height: 36
                        empty_text: "起个名字，如：雨后书斋"
                    }
                    theme_save_btn := Button{
                        width: Fit height: 36
                        padding: Inset{left: 16 right: 16 top: 0 bottom: 0}
                        enable_long_press: true
                        text: "保存并收藏"
                    }
                    theme_reset_btn := ButtonFlat{
                        width: Fit height: 36
                        padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                        enable_long_press: true
                        text: "重置"
                    }
                    theme_delete_btn := ButtonFlat{
                        visible: false
                        width: Fit height: 36
                        padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                        enable_long_press: true
                        text: "删除"
                    }
                }

                theme_editor_status := Label{
                    width: Fill height: Fit
                    padding: 0
                    text: ""
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 10
                }
            }
        }
    }
}
