//! Modal dialogs and popovers (image viewer, import/LAN, reader customise, library rename/tag/delete).

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // Keep the slider's native drag handling while drawing the reading controls
    // as a quiet gray track, cyan progress, and an always-visible white thumb.
    let ReaderLayoutSlider = SliderMinimal{
        width: Fill height: 24
        margin: 0
        label_walk: Walk{width: 0 height: 0 margin: 0}
        text_input: TextInput{width: 0 height: 0}
        draw_bg +: {
            label_size: 0.
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                let radius = 8.
                let center_y = self.rect_size.y * 0.5
                let track_x = radius
                let track_width = max(0., self.rect_size.x - radius * 2.)
                let thumb_x = track_x + track_width * self.slide_pos

                sdf.box(track_x, center_y - 2.5, track_width, 5., 2.)
                sdf.fill(#b9c2c6)
                sdf.box(track_x, center_y - 2.5, max(0., thumb_x - track_x), 5., 2.)
                sdf.fill(#20b9c5)
                sdf.circle(thumb_x, center_y, radius)
                sdf.fill_keep(#fff)
                sdf.stroke(#cbd5d8, 1.)
                return sdf.result
            }
        }
    }

    mod.widgets.ReaderImageModal = Modal{
        content +: {
            width: Fill height: Fill
            image_viewer_card := RoundedView{
                width: Fill height: Fill
                new_batch: true
                flow: Overlay
                margin: Inset{left: 18 right: 18 top: 18 bottom: 18}
                padding: 12
                draw_bg.color: theme.color_bg_container
                draw_bg.border_radius: 10.0
                image_viewer_center := View{
                    width: Fill height: Fill
                    align: Center
                    image_viewer_image := Image{
                        width: 1 height: 1
                        fit: ImageFit.Stretch
                    }
                }
                image_viewer_close_row := View{
                    width: Fill height: Fit
                    align: Align{x: 1.0}
                    image_viewer_close := ButtonFlat{text: "关闭"}
                }
            }
        }
    }

    mod.widgets.LibraryImportModal = Modal{
        align: TopLeft
        content +: {
            width: 480 height: 460
            library_import_card := RoundedView{
                width: Fill height: Fill
                new_batch: true
                flow: Down spacing: 12 padding: 16
                draw_bg.color: theme.color_bg_container
                draw_bg.border_radius: 14.0
                library_import_title := Label{width: Fill height: 28 padding: 0 text: "导入书籍" draw_text.text_style.font_size: 16}
                library_import_scroll := ScrollYView{
                    width: Fill height: Fill flow: Down spacing: 12
                    library_import_choices := View{
                        width: Fill height: Fit flow: Down spacing: 12
                        library_import_local := ButtonFlat{
                            visible: #(cfg!(any(
                                target_os = "android",
                                target_os = "ios",
                                target_os = "macos",
                                target_os = "windows",
                                target_os = "linux"
                            )))
                            width: Fill height: 44 margin: 0 text: "本机文件"
                        }
                        library_import_lan := ButtonFlat{
                            width: Fill height: 44 margin: 0 text: "局域网传书"
                        }
                    }
                    library_import_receiver := View{
                        visible: false
                        width: Fill height: Fit flow: Down spacing: 12
                        library_import_instructions := TextBox{
                            width: Fill height: Fit padding: 0
                            flow: Flow.Right{wrap: true}
                            text: "两台设备连接同一 Wi-Fi，在电脑浏览器打开下方网址，选择 EPUB / PDF 上传。关闭界面或切到后台仍可接收。"
                            draw_text.text_style.font_size: 10
                        }
                        library_import_address := View{
                            width: Fill height: Fit flow: Down spacing: 12
                            library_import_urls := TextInput{
                                width: Fill height: 92 empty_text: ""
                                is_read_only: true is_multiline: true
                                flow: Flow.Right{wrap: true}
                                draw_text.text_style.font_size: 10
                            }
                            library_import_copy := ButtonFlat{width: Fill height: 40 text: "复制网址"}
                        }
                        library_import_background := ButtonFlat{
                            visible: #(cfg!(target_os = "android"))
                            width: Fill height: 40 text: "允许后台接收"
                        }
                        library_import_restart := ButtonFlat{visible: false width: Fill height: 40 text: "重新开启"}
                    }
                    library_import_status := TextBox{
                        visible: false
                        width: Fill height: Fit padding: 0
                        flow: Flow.Right{wrap: true}
                        text: ""
                        draw_text.text_style.font_size: 10
                    }
                }
                library_import_stop := ButtonFlat{visible: false width: Fill height: 40 text: "停止接收"}
                library_import_close := ButtonFlat{width: Fill height: 44 margin: 0 text: "关闭界面"}
            }
        }
    }

    mod.widgets.ReaderCustomiseModal = Modal{
        align: TopLeft
        bg_view +: {draw_bg.color: #0000}
        content +: {
            width: 316 height: 410 flow: Down spacing: 0
            clip_x: false clip_y: false
            reader_settings_arrow_row := View{
                width: Fill height: 10 flow: Right
                reader_settings_arrow := ReaderPopoverArrow{}
            }
            reader_customise_card := RoundedShadowView{
                width: Fill height: 400
                // Fixed segments take hits before scrolled-out
                // children whose retained areas may overlap them.
                event_order: #(EventOrder::Down)
                new_batch: true
                flow: Down spacing: 8 padding: 16
                draw_bg.color: theme.color_bg_container
                draw_bg.border_radius: 14.0
                draw_bg.shadow_color: #0003
                draw_bg.shadow_radius: 16.0
                draw_bg.shadow_offset: vec2(0, 5)
                reader_settings_segments := RoundedView{
                    width: Fill height: 52 flow: Right spacing: 0 padding: 4
                    draw_bg.color: #xf0f0ee
                    draw_bg.border_radius: 13.0
                    reader_settings_tab_theme := mod.widgets.ReaderSettingsSegment{text: "Theme"}
                    reader_settings_tab_text := mod.widgets.ReaderSettingsSegment{text: "Text"}
                    reader_settings_tab_annotations := mod.widgets.ReaderSettingsSegment{text: "Annotations"}
                }
                reader_customise_scroll := ScrollYView{
                    width: Fill height: Fill
                    flow: Down spacing: 5
                    scroll_bars +: {scroll_bar_y +: {draw_bg +: {
                        color: #0000 color_hover: #0000 color_drag: #0000
                        border_color: #0000 border_color_hover: #0000 border_color_drag: #0000
                        border_size: 0.0
                    }}}
                    reader_customise_theme_section := View{
                        width: Fill height: Fit flow: Down spacing: 8
                        reader_theme_modes := View{
                            width: Fill height: Fit flow: Down spacing: 8
                            View{
                                width: Fill height: 42 flow: Right spacing: 8
                                reader_mode_original := ButtonFlat{width: 88 height: 42 margin: 0 enable_long_press: true text: "Original"}
                                reader_mode_quiet := ButtonFlat{width: 88 height: 42 margin: 0 enable_long_press: true text: "Quiet"}
                                reader_mode_paper := ButtonFlat{width: 88 height: 42 margin: 0 enable_long_press: true text: "Paper"}
                            }
                            View{
                                width: Fill height: 42 flow: Right spacing: 8
                                reader_mode_sepia := ButtonFlat{width: 88 height: 42 margin: 0 enable_long_press: true text: "Sepia"}
                                reader_mode_calm := ButtonFlat{width: 88 height: 42 margin: 0 enable_long_press: true text: "Calm"}
                                reader_mode_snow := ButtonFlat{width: 88 height: 42 margin: 0 enable_long_press: true text: "Snow"}
                            }
                        }
                        reader_quick_pen_row := View{
                            width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                            reader_quick_pen_label := mod.widgets.SettingsColorTitle{width: 164 text: "Pen"}
                            reader_quick_pen_options := mod.widgets.SettingsColorPicker{
                                height: Fit
                                reader_quick_pen_vermilion := mod.widgets.SettingsColorSwatch{}
                                reader_quick_pen_cobalt := mod.widgets.SettingsColorSwatch{}
                                reader_quick_pen_moss := mod.widgets.SettingsColorSwatch{}
                                reader_quick_pen_graphite := mod.widgets.SettingsColorSwatch{}
                                reader_quick_pen_name := mod.widgets.SettingsColorName{}
                            }
                        }
                        reader_customise_highlight_row := View{
                            width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                            reader_customise_highlight_label := Label{width: 164 text: "Highlight Color"}
                            reader_customise_highlight_options := mod.widgets.SettingsColorPicker{
                                height: Fit
                                reader_customise_highlight_yellow := mod.widgets.SettingsColorSwatch{}
                                reader_customise_highlight_green := mod.widgets.SettingsColorSwatch{}
                                reader_customise_highlight_blue := mod.widgets.SettingsColorSwatch{}
                                reader_customise_highlight_pink := mod.widgets.SettingsColorSwatch{}
                                reader_customise_highlight_name := mod.widgets.SettingsColorName{}
                            }
                        }
                        reader_customise_reset := ButtonFlatter{width: Fill height: 42 margin: 0 text: "Reset Theme"}
                    }
                    reader_preview := RoundedView{
                        width: Fill height: 180
                        new_batch: true
                        flow: Down spacing: 6 padding: 16
                        draw_bg.color: #f7f4ea
                        draw_bg.border_radius: 10.0
                        reader_preview_heading := Label{
                            width: Fill height: Fit
                            text: "Ruby 注音验证"
                            draw_text.text_style.font_size: 15
                        }
                        reader_preview_scroll := ScrollYView{
                            width: Fill height: Fill
                            scroll_bars +: {scroll_bar_y +: {draw_bg +: {
                                color: #0000 color_hover: #0000 color_drag: #0000
                                border_color: #0000 border_color_hover: #0000 border_color_drag: #0000
                                border_size: 0.0
                            }}}
                            reader_preview_columns := View{
                                width: Fill height: Fit
                                flow: Right spacing: 12
                                reader_preview_text := Html{
                                    width: Fill height: Fit
                                    // First-row ruby paints above Html's measured text box.
                                    clip_y: false
                                    selectable: false
                                    ruby := mod.widgets.RubyWord{preview: true}
                                }
                                reader_preview_second_column := View{
                                    visible: false
                                    width: Fill height: Fit
                                    clip_y: false
                                    reader_preview_text_second := Html{
                                        width: Fill height: Fit
                                        clip_y: false
                                        selectable: false
                                        ruby := mod.widgets.RubyWord{preview: true}
                                    }
                                }
                            }
                        }
                    }
                    reader_customise_font_row := View{
                        width: Fill height: Fit
                        flow: Right spacing: 8
                        align: Align{y: 0.5}
                        reader_customise_font_label := Label{width: Fill text: "Font"}
                        reader_customise_font_field := View{
                            width: 180 height: 32 flow: Overlay
                            reader_customise_font_choice := ButtonFlat{
                                width: Fill height: Fill margin: 0
                                enable_long_press: true
                                align: Align{x: 0.0 y: 0.5}
                                padding: Inset{left: 12 right: 26 top: 0 bottom: 0}
                                text: "Original"
                            }
                            View{
                                width: Fill height: Fill align: Align{x: 1.0 y: 0.5}
                                padding: Inset{right: 10}
                                reader_customise_font_caret := ReaderFontCaret{}
                            }
                        }
                    }
                    reader_customise_size_row := View{
                        width: Fill height: Fit
                        flow: Right spacing: 8
                        align: Align{y: 0.5}
                        reader_customise_size_label := Label{width: 164 text: "Text Size"}
                        reader_customise_size_controls := View{
                            width: Fill height: Fit
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            reader_customise_size_minus := ButtonFlat{width: 32 height: 32 margin: 0 padding: 0 text: "−" draw_text.text_style.font_size: 19}
                            reader_customise_size_slider := ReaderLayoutSlider{
                                min: 8. max: 20. step: 1. precision: 0
                                draw_bg +: {
                                    pixel: fn() {
                                        let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                                        let radius = 7.0
                                        let cy = self.rect_size.y * 0.5
                                        let tw = max(0.0, self.rect_size.x - radius * 2.0)
                                        let tx = radius + tw * self.slide_pos
                                        sdf.box(radius, cy - 1.5, tw, 3.0, 1.0)
                                        sdf.fill(#b9b5aa)
                                        sdf.box(radius, cy - 1.5, tw * self.slide_pos, 3.0, 1.0)
                                        sdf.fill(#3c7d40)
                                        sdf.circle(tx, cy, radius)
                                        sdf.fill(#3c7d40)
                                        return sdf.result
                                    }
                                }
                            }
                            reader_customise_size_plus := ButtonFlat{width: 32 height: 32 margin: 0 padding: 0 text: "+" draw_text.text_style.font_size: 19}
                            reader_customise_size_value := Label{width: 24 text: "11"}
                        }
                    }
                    reader_customise_gloss_title := Label{
                        text: "Word Annotations"
                        draw_text.text_style.font_size: 13
                    }
                    reader_customise_gloss_enable := CheckBox{text: "Show word annotations"}
                    reader_customise_gloss_size_row := View{
                        width: Fill height: Fit flow: Right spacing: 8
                        align: Align{y: 0.5}
                        reader_customise_gloss_size_label := Label{width: 164 text: "Annotation Size"}
                        reader_customise_gloss_size_controls := View{
                            width: Fill height: Fit
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            reader_customise_gloss_size_slider := ReaderLayoutSlider{min: 6. max: 12. step: 0. precision: 1}
                            reader_customise_gloss_size_value := Label{width: 58 text: "7.5"}
                        }
                    }
                    reader_customise_gloss_color_row := View{
                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                        reader_customise_gloss_color_label := mod.widgets.SettingsColorTitle{width: 164 text: "Annotation Color"}
                        reader_customise_gloss_color_options := View{
                            width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                            reader_customise_gloss_color_green := mod.widgets.SettingsColorSwatch{}
                            reader_customise_gloss_color_blue := mod.widgets.SettingsColorSwatch{}
                            reader_customise_gloss_color_orange := mod.widgets.SettingsColorSwatch{}
                            reader_customise_gloss_color_gray := mod.widgets.SettingsColorSwatch{}
                            reader_customise_gloss_color_name := mod.widgets.SettingsColorName{}
                        }
                    }
                    reader_customise_gloss_bg_row := View{
                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                        reader_customise_gloss_bg_label := mod.widgets.SettingsColorTitle{width: 164 text: "Annotation Background"}
                        reader_customise_gloss_bg_options := View{
                            width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                            reader_customise_gloss_bg_none := mod.widgets.SettingsColorSwatch{}
                            reader_customise_gloss_bg_gray := mod.widgets.SettingsColorSwatch{}
                            reader_customise_gloss_bg_green := mod.widgets.SettingsColorSwatch{}
                            reader_customise_gloss_bg_blue := mod.widgets.SettingsColorSwatch{}
                            reader_customise_gloss_bg_name := mod.widgets.SettingsColorName{}
                        }
                    }
                    reader_customise_word_color_row := View{
                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                        reader_customise_word_color_label := mod.widgets.SettingsColorTitle{width: 164 text: "Word Color"}
                        reader_customise_word_color_options := View{
                            width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                            reader_customise_word_color_default := mod.widgets.SettingsColorSwatch{}
                            reader_customise_word_color_green := mod.widgets.SettingsColorSwatch{}
                            reader_customise_word_color_blue := mod.widgets.SettingsColorSwatch{}
                            reader_customise_word_color_orange := mod.widgets.SettingsColorSwatch{}
                            reader_customise_word_color_name := mod.widgets.SettingsColorName{}
                        }
                    }
                    reader_customise_word_bg_row := View{
                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                        reader_customise_word_bg_label := mod.widgets.SettingsColorTitle{width: 164 text: "Word Background"}
                        reader_customise_word_bg_options := View{
                            width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                            reader_customise_word_bg_none := mod.widgets.SettingsColorSwatch{}
                            reader_customise_word_bg_gray := mod.widgets.SettingsColorSwatch{}
                            reader_customise_word_bg_green := mod.widgets.SettingsColorSwatch{}
                            reader_customise_word_bg_blue := mod.widgets.SettingsColorSwatch{}
                            reader_customise_word_bg_name := mod.widgets.SettingsColorName{}
                        }
                    }
                    reader_customise_annotations_reset := ButtonFlat{
                        width: Fill height: 36 margin: 0 padding: 0
                        enable_long_press: true
                        align: Align{x: 0.0 y: 0.5} text: "↶  重置注音设置"
                    }
                    reader_customise_line_row := View{
                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                        reader_customise_line_label := Label{width: 64 text: "行距"}
                        reader_customise_line_controls := RoundedView{
                            width: Fill height: Fit flow: Right padding: 2 new_batch: true
                            draw_bg.border_radius: 10.0
                            reader_spacing_snug := ReaderSettingsSegment{height: 32 text: "紧凑" draw_text.text_style.font_size: 11}
                            reader_spacing_even := ReaderSettingsSegment{height: 32 text: "适中" draw_text.text_style.font_size: 11}
                            reader_spacing_airy := ReaderSettingsSegment{height: 32 text: "宽松" draw_text.text_style.font_size: 11}
                        }
                    }
                    reader_customise_margin_row := View{
                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                        reader_customise_margin_label := Label{width: 64 text: "宽度"}
                        reader_customise_margin_controls := RoundedView{
                            width: Fill height: Fit flow: Right padding: 2 new_batch: true
                            draw_bg.border_radius: 10.0
                            reader_width_narrow := ReaderSettingsSegment{height: 32 text: "窄" draw_text.text_style.font_size: 11}
                            reader_width_even := ReaderSettingsSegment{height: 32 text: "适中" draw_text.text_style.font_size: 11}
                            reader_width_wide := ReaderSettingsSegment{height: 32 text: "宽" draw_text.text_style.font_size: 11}
                        }
                    }
                    reader_customise_align_row := View{
                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                        reader_customise_align_label := Label{width: 64 text: "对齐"}
                        reader_customise_align_controls := RoundedView{
                            width: Fill height: Fit flow: Right padding: 2 new_batch: true
                            draw_bg.border_radius: 10.0
                            reader_align_left := ReaderSettingsSegment{height: 32 text: "左对齐" draw_text.text_style.font_size: 11}
                            reader_align_justified := ReaderSettingsSegment{height: 32 text: "两端对齐" draw_text.text_style.font_size: 11}
                        }
                    }
                    reader_customise_paragraph_row := View{
                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                        reader_customise_paragraph_label := Label{width: 64 text: "段落"}
                        reader_customise_paragraph_controls := RoundedView{
                            width: Fill height: Fit flow: Right padding: 2 new_batch: true
                            draw_bg.border_radius: 10.0
                            reader_paragraph_spaced := ReaderSettingsSegment{height: 32 text: "段间留白" draw_text.text_style.font_size: 11}
                            reader_paragraph_indented := ReaderSettingsSegment{height: 32 text: "首行缩进" draw_text.text_style.font_size: 11}
                        }
                    }
                    reader_customise_columns_row := View{
                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                        reader_customise_columns_title := Label{width: 64 text: "分栏" draw_text.text_style.font_size: 11}
                        reader_customise_columns_controls := RoundedView{
                            width: Fill height: Fit flow: Right padding: 2 new_batch: true
                            draw_bg.border_radius: 10.0
                            reader_customise_columns_one := ReaderSettingsSegment{height: 32 text: "单栏" draw_text.text_style.font_size: 11}
                            reader_customise_columns_two := ReaderSettingsSegment{height: 32 text: "双栏" draw_text.text_style.font_size: 11}
                            reader_customise_columns_auto := ReaderSettingsSegment{height: 32 text: "自动" draw_text.text_style.font_size: 11}
                        }
                    }
                    reader_customise_text_reset := ButtonFlat{
                        width: Fill height: 36 margin: 0 padding: 0
                        align: Align{x: 0.0 y: 0.5} text: "↶  重置文本设置"
                    }
                }
            }
            // Its own scroll viewport keeps all 14 options reachable
            // without resizing any settings section or shrinking text.
            reader_customise_font_menu := RoundedShadowView{
                visible: false width: 180 height: 264
                new_batch: true flow: Down padding: 3
                draw_bg.color: theme.color_bg_container
                draw_bg.border_radius: 3.0
                draw_bg.border_size: 0.75
                draw_bg.shadow_color: #0000
                draw_bg.shadow_radius: 0.0
                reader_customise_font_scroll := ScrollYView{
                    width: Fill height: Fill flow: Down spacing: 0
                    scroll_bars +: {scroll_bar_y +: {draw_bg +: {
                        color: #0000 color_hover: #0000 color_drag: #0000
                        border_color: #0000 border_color_hover: #0000 border_color_drag: #0000
                        border_size: 0.0
                    }}}
                    reader_font_canela := mod.widgets.ReaderFontMenuItem{text: "Canela"}
                    reader_font_original := mod.widgets.ReaderFontMenuItem{text: "Original"}
                    reader_font_athelas := mod.widgets.ReaderFontMenuItem{text: "Athelas"}
                    reader_font_avenir := mod.widgets.ReaderFontMenuItem{text: "Avenir Next"}
                    reader_font_charter := mod.widgets.ReaderFontMenuItem{text: "Charter"}
                    reader_font_georgia := mod.widgets.ReaderFontMenuItem{text: "Georgia"}
                    reader_font_iowan := mod.widgets.ReaderFontMenuItem{text: "Iowan"}
                    reader_font_palatino := mod.widgets.ReaderFontMenuItem{text: "Palatino"}
                    reader_font_proxima := mod.widgets.ReaderFontMenuItem{text: "Proxima Nova"}
                    reader_font_publico := mod.widgets.ReaderFontMenuItem{text: "Publico"}
                    reader_font_san_francisco := mod.widgets.ReaderFontMenuItem{text: "San Francisco"}
                    reader_font_new_york := mod.widgets.ReaderFontMenuItem{text: "New York"}
                    reader_font_seravek := mod.widgets.ReaderFontMenuItem{text: "Seravek"}
                    reader_font_times := mod.widgets.ReaderFontMenuItem{text: "Times New Roman"}
                }
            }
        }
    }

    mod.widgets.LibraryTagModal = Modal{
    content +: {
        width: 360 height: Fit
        tag_modal_card := RoundedView{
            width: Fill height: Fit
            new_batch: true
            flow: Down spacing: 12 padding: 22
            draw_bg.color: theme.color_bg_container
            draw_bg.border_radius: 10.0
            library_tag_modal_title := Label{
                width: Fill
                text: "编辑标签"
                draw_text.text_style.font_size: 15
            }
            library_tag_input := TextInput{
                width: Fill height: 40
                empty_text: "例如：小说, 技术, 待读"
            }
            library_tag_hint := Label{
                width: Fill height: Fit
                text: "使用逗号分隔；每本书最多 8 个标签，每个最多 24 个字符。"
                draw_text.color: theme.color_label_inner_inactive
                draw_text.text_style.font_size: 9
            }
            library_tag_status := Label{
                width: Fill height: Fit
                text: ""
                draw_text.color: theme.color_highlight
                draw_text.text_style.font_size: 9
            }
            library_tag_actions := View{
                width: Fill height: Fit
                flow: Right spacing: 8
                align: Align{x: 1.0 y: 0.5}
                library_tag_cancel := ButtonFlat{text: "取消"}
                library_tag_save := Button{text: "保存"}
            }
        }
    }
        }

    mod.widgets.LibraryDeleteModal = Modal{
        content +: {
            width: 380 height: Fit
            library_delete_card := RoundedView{
                width: Fill height: Fit
                new_batch: true
                flow: Down spacing: 14 padding: 22
                draw_bg.color: theme.color_bg_container
                draw_bg.border_radius: 10.0
                library_delete_modal_title := Label{
                    width: Fill
                    text: "删除书籍"
                    draw_text.text_style.font_size: 15
                }
                library_delete_modal_message := Label{
                    width: Fill height: Fit
                    text: ""
                    draw_text.color: theme.color_label_inner_inactive
                    draw_text.text_style.font_size: 10
                }
                library_delete_actions := View{
                    width: Fill height: Fit
                    flow: Right spacing: 8
                    align: Align{x: 1.0 y: 0.5}
                    library_delete_cancel := ButtonFlat{text: "取消"}
                    library_delete_confirm := Button{text: "确认删除"}
                }
            }
        }
    }

    mod.widgets.LibraryRenameModal = Modal{
        content +: {
            width: 400 height: Fit
            library_rename_card := RoundedView{
                width: Fill height: Fit
                new_batch: true
                flow: Down spacing: 12 padding: 22
                draw_bg.color: theme.color_bg_container
                draw_bg.border_radius: 10.0
                library_rename_title := Label{
                    width: Fill
                    text: "重新命名"
                    draw_text.text_style.font_size: 15
                }
                library_rename_input := TextInput{
                    width: Fill height: 40
                    empty_text: "输入新的书名"
                }
                library_rename_status := Label{
                    width: Fill height: Fit
                    text: ""
                    draw_text.color: theme.color_highlight
                    draw_text.text_style.font_size: 9
                }
                library_rename_actions := View{
                    width: Fill height: Fit
                    flow: Right spacing: 8
                    align: Align{x: 1.0 y: 0.5}
                    library_rename_cancel := ButtonFlat{text: "取消"}
                    library_rename_save := Button{text: "保存"}
                }
            }
        }
    }
}
