//! Application & reader settings page layout.

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let SettingsOptionTab = mod.widgets.AppRadioTab{
        height: Fit
        padding: Inset{left: 10 right: 10 top: 6 bottom: 6}
    }

    mod.widgets.PageSettings = ScrollYView{
    width: Fill height: Fill
    flow: Down padding: 24 spacing: 12
    settings_title := Label{ text: "设置" draw_text.text_style: theme.font_bold{font_size: 20} }
    settings_reading_heading := Label{
        text: "阅读"
        draw_text.text_style.font_size: 13
        draw_text.color: theme.color_label_inner_inactive
    }
    language_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12
        align: Align{y: 0.5}
        language_label := Label{text: "界面语言"}
        language_chinese := SettingsOptionTab{text: "中文"}
        language_english := SettingsOptionTab{text: "英文"}
    }
    english_level_section := View{
        width: Fill height: Fit
        flow: Down spacing: 8
        english_level_row := View{
            width: Fill height: Fit
            flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12
            align: Align{y: 0.5}
            english_level_label := Label{text: "英文水平"}
            english_level_choice := DropDown{
                popup_menu_position: mod.widgets.PopupMenuPosition.BelowInput
                width: 180 height: 32
                align: Align{x: 0.0 y: 0.5}
                padding: Inset{left: 12 right: 24 top: 0 bottom: 0}
                labels: ["A1-入门", "A2-初级", "B1-中级", "B2-中高级", "C1-高级", "C2-精通", "C3-自定义"]
            }
        }
        english_level_hint := Label{
            width: Fill height: Fit
            flow: Flow.Right{wrap: true}
            text: "水平越高，注音越少；C3 仅注音有道导入词。已认识词不注音。"
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 9
        }
    }
    theme_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12
        align: Align{y: 0.5}
        theme_label := Label{text: "外观主题"}
        theme_dark := SettingsOptionTab{text: "深色"}
        theme_light := SettingsOptionTab{text: "浅色"}
    }
    reader_background_row := View{
        width: Fill height: Fit
        flow: Right spacing: 12
        align: Align{y: 0.5}
        reader_background_label := Label{text: "阅读背景"}
        reader_background_options := View{
            width: Fit height: Fit
            flow: Right spacing: 8
            align: Align{y: 0.5}
            reader_background_paper := SettingsOptionTab{text: "纸白"}
            reader_background_sepia := SettingsOptionTab{text: "米黄"}
            reader_background_sage := SettingsOptionTab{text: "浅绿"}
            reader_background_night := SettingsOptionTab{text: "夜间"}
            reader_background_theme := SettingsOptionTab{text: "跟随主题"}
        }
    }
    reader_turn_mode_row := View{
        width: Fill height: Fit
        flow: Right spacing: 12
        align: Align{y: 0.5}
        reader_turn_mode_label := Label{text: "翻页方式"}
        reader_turn_mode_options := View{
            width: Fit height: Fit
            flow: Right spacing: 8
            align: Align{y: 0.5}
            reader_turn_curl := SettingsOptionTab{text: "仿真翻页"}
            reader_turn_slide := SettingsOptionTab{text: "左右滑动"}
            reader_turn_scroll := SettingsOptionTab{text: "上下滚动"}
        }
    }
    reader_scroll_hint := Label{
        visible: false
        width: Fill height: Fit
        flow: Flow.Right{wrap: true}
        text: "上下滚动使用单列连续正文，不显示页码。"
    }
    reader_columns_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12
        align: Align{y: 0.5}
        reader_columns_label := Label{text: "正文分栏"}
        reader_columns_one := SettingsOptionTab{text: "单列"}
        reader_columns_two := SettingsOptionTab{text: "双列"}
        reader_columns_auto := SettingsOptionTab{text: "自动"}
    }
    font_family_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12
        align: Align{y: 0.5}
        font_family_label := Label{text: "正文字体"}
        reader_font_choice := DropDown{
            popup_menu_position: mod.widgets.PopupMenuPosition.BelowInput
            width: 190 height: 32
            align: Align{x: 0.0 y: 0.5}
            padding: Inset{left: 12 right: 24 top: 0 bottom: 0}
            labels: ["Original"]
        }
    }
    line_spacing_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12
        align: Align{y: 0.5}
        line_spacing_label := Label{text: "正文行距"}
        reader_spacing_default := SettingsOptionTab{text: "默认"}
        reader_spacing_comfortable := SettingsOptionTab{text: "舒适"}
        reader_spacing_relaxed := SettingsOptionTab{text: "宽松"}
    }
    font_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12
        align: Align{ y: 0.5 }
        font_size_title := Label{ text: "正文字号" }
        font_dec := ButtonFlat{ text: "A-" }
        font_size_label := Label{ text: "默认" }
        font_inc := ButtonFlat{ text: "A+" }
    }
    gloss_enable_row := View{
        width: Fill height: Fit
        spacing: 12
        align: Align{ y: 0.5 }
        gloss_enable := CheckBox{ width: Fill text: "生词注音（关闭则原样显示文章）" }
    }
    gloss_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12
        align: Align{ y: 0.5 }
        gloss_size_title := Label{ text: "注音字号" }
        gloss_dec := ButtonFlat{ text: "A-" }
        gloss_size_label := Label{ text: "7.5" }
        gloss_inc := ButtonFlat{ text: "A+" }
    }
    // Wrapped rows use row_align rather than align.y.
    gloss_color_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12 align: Align{y: 0.5}
        gloss_color_title := mod.widgets.SettingsColorTitle{text: "注音字色"}
        gloss_color_picker := mod.widgets.SettingsColorPicker{
            gc0 := mod.widgets.SettingsColorSwatch{}
            gc1 := mod.widgets.SettingsColorSwatch{}
            gc2 := mod.widgets.SettingsColorSwatch{}
            gc3 := mod.widgets.SettingsColorSwatch{}
            gloss_color_name := mod.widgets.SettingsColorName{text: "青"}
        }
    }
    gloss_bg_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12 align: Align{y: 0.5}
        gloss_bg_title := mod.widgets.SettingsColorTitle{text: "注音背景"}
        gloss_bg_picker := mod.widgets.SettingsColorPicker{
            gb0 := mod.widgets.SettingsColorSwatch{}
            gb1 := mod.widgets.SettingsColorSwatch{}
            gb2 := mod.widgets.SettingsColorSwatch{}
            gb3 := mod.widgets.SettingsColorSwatch{}
            gloss_bg_name := mod.widgets.SettingsColorName{text: "无"}
        }
    }
    word_color_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12 align: Align{y: 0.5}
        word_color_title := mod.widgets.SettingsColorTitle{text: "词字色"}
        word_color_picker := mod.widgets.SettingsColorPicker{
            wc0 := mod.widgets.SettingsColorSwatch{}
            wc1 := mod.widgets.SettingsColorSwatch{}
            wc2 := mod.widgets.SettingsColorSwatch{}
            wc3 := mod.widgets.SettingsColorSwatch{}
            word_color_name := mod.widgets.SettingsColorName{text: "默认"}
        }
    }
    word_bg_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12 align: Align{y: 0.5}
        word_bg_title := mod.widgets.SettingsColorTitle{text: "词背景"}
        word_bg_picker := mod.widgets.SettingsColorPicker{
            wb0 := mod.widgets.SettingsColorSwatch{}
            wb1 := mod.widgets.SettingsColorSwatch{}
            wb2 := mod.widgets.SettingsColorSwatch{}
            wb3 := mod.widgets.SettingsColorSwatch{}
            word_bg_name := mod.widgets.SettingsColorName{text: "无"}
        }
    }
    settings_text_heading := Label{
        text: "文本"
        draw_text.text_style.font_size: 13
        draw_text.color: theme.color_label_inner_inactive
    }
    sel_color_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12 align: Align{y: 0.5}
        selection_color_title := mod.widgets.SettingsColorTitle{text: "选中颜色"}
        selection_color_picker := mod.widgets.SettingsColorPicker{
            sc0 := mod.widgets.SettingsColorSwatch{}
            sc1 := mod.widgets.SettingsColorSwatch{}
            sc2 := mod.widgets.SettingsColorSwatch{}
            sc3 := mod.widgets.SettingsColorSwatch{}
            selection_color_name := mod.widgets.SettingsColorName{text: "青"}
        }
    }
    hl_color_row := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12 align: Align{y: 0.5}
        highlight_color_title := mod.widgets.SettingsColorTitle{text: "高亮颜色"}
        highlight_color_picker := mod.widgets.SettingsColorPicker{
            hc0 := mod.widgets.SettingsColorSwatch{}
            hc1 := mod.widgets.SettingsColorSwatch{}
            hc2 := mod.widgets.SettingsColorSwatch{}
            hc3 := mod.widgets.SettingsColorSwatch{}
            highlight_color_name := mod.widgets.SettingsColorName{text: "黄"}
        }
    }
    settings_hint := Label{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true}
        text: "阅读设置与外观主题更改后自动保存在本机。"
        draw_text.color: theme.color_label_inner_inactive
        draw_text.text_style.font_size: 9
    }
    ai_settings_heading := Label{
        text: "AI（OpenAI 兼容接口）"
        draw_text.text_style.font_size: 13
        draw_text.color: theme.color_label_inner_inactive
    }
    ai_endpoint := TextInput{
        width: Fill height: 38
        empty_text: "API 根地址或完整 /chat/completions 地址"
    }
    ai_model := TextInput{
        width: Fill height: 38
        empty_text: "模型名称（必填）"
    }
    ai_api_key := TextInput{
        width: Fill height: 38
        is_password: true
        empty_text: "API Key（本地免鉴权服务可留空）"
    }
    ai_settings_actions := View{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 12
        ai_save := Button{ height: 34 text: "保存 AI 设置" }
        reload_button := Button{ height: 34 text: "重载示例章节" }
    }
    ai_settings_status := Label{
        width: Fill height: Fit
        flow: Flow.Right{wrap: true}
        text: "密钥保存在本机应用数据库中。"
        draw_text.color: theme.color_label_inner_inactive
        draw_text.text_style.font_size: 9
    }
    local_ai_section := View{
        visible: false
        width: Fill height: Fit
        flow: Down spacing: 9
        local_ai_heading := Label{
            text: "本地 AI（桌面 llama.cpp）"
            draw_text.text_style.font_size: 13
            draw_text.color: theme.color_label_inner_inactive
        }
        local_ai_description := Label{
            width: Fill height: Fit
            flow: Flow.Right{wrap: true}
            text: "填写已安装的 llama-server 与 GGUF 文件路径。服务只监听 127.0.0.1；启动后聊天会自动切换到本地模型。"
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 9
        }
        local_ai_binary := TextInput{
            width: Fill height: 38
            empty_text: "llama-server 路径，或 PATH 中的 llama-server"
        }
        local_ai_model_path := TextInput{
            width: Fill height: 38
            empty_text: "GGUF 模型完整路径"
        }
        local_ai_numbers := View{
            width: Fill height: Fit
            flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 10
            align: Align{y: 0.5}
            local_ai_port_label := Label{text: "端口"}
            local_ai_port := TextInput{
                width: 72 height: 38
                is_numeric_only: true
                text: "8080"
            }
            local_ai_context_label := Label{text: "上下文"}
            local_ai_context := TextInput{
                width: 82 height: 38
                is_numeric_only: true
                text: "4096"
            }
            local_ai_threads_label := Label{text: "线程（0=自动）"}
            local_ai_threads := TextInput{
                width: 62 height: 38
                is_numeric_only: true
                text: "0"
            }
            local_ai_gpu_layers_label := Label{text: "GPU 层"}
            local_ai_gpu_layers := TextInput{
                width: 62 height: 38
                is_numeric_only: true
                text: "0"
            }
        }
        local_ai_auto_start := CheckBox{
            width: Fill
            text: "应用启动时自动加载本地模型"
        }
        local_ai_actions := View{
            width: Fill height: Fit
            flow: Flow.Right{wrap: true row_align: RowAlign.Center} spacing: 10
            local_ai_start := Button{height: 34 text: "启动并使用"}
            local_ai_save := ButtonFlat{height: 34 text: "仅保存设置"}
            local_ai_stop := ButtonFlatter{
                visible: false
                height: 34
                text: "停止本地服务"
            }
        }
        local_ai_status := Label{
            width: Fill height: Fit
            flow: Flow.Right{wrap: true}
            text: "本地服务未启动。macOS 可通过 brew install llama.cpp 安装。"
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 9
        }
    }
    }
}
