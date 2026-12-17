//! Vocabulary book projection, filtering, flashcard review, and reading statistics.

use crate::app::*;

impl App {
    pub(in crate::app) fn apply_statistics(&self, cx: &mut Cx, snapshot: &StatisticsSnapshot) {
        let mut controls = AppUiIndex::default();
        controls.begin_projection(&self.ui);
        let english = app_language() == AppLanguage::English;
        for (id, text) in [
            (
                id!(profile_notes),
                if english {
                    format!("{} total", snapshot.total_notes)
                } else {
                    format!("累计 {} 条", snapshot.total_notes)
                },
            ),
            (
                id!(profile_reading),
                if english {
                    format!(
                        "{} {}",
                        snapshot.reading_books,
                        if snapshot.reading_books == 1 {
                            "book"
                        } else {
                            "books"
                        }
                    )
                } else {
                    format!("累计 {} 本", snapshot.reading_books)
                },
            ),
            (
                id!(profile_completed),
                if english {
                    format!(
                        "{} {}",
                        snapshot.completed_books,
                        if snapshot.completed_books == 1 {
                            "book"
                        } else {
                            "books"
                        }
                    )
                } else {
                    format!("累计 {} 本", snapshot.completed_books)
                },
            ),
            (
                id!(profile_duration),
                Self::format_reading_duration(snapshot.total_reading_seconds),
            ),
        ] {
            controls
                .widget(cx, &[id])
                .label(cx, ids!(metric_description))
                .set_text(cx, &text);
        }
        controls.label(cx, ids!(profile_status)).set_text(cx, "");
        controls.widget(cx, ids!(page_profile)).redraw(cx);
        controls.label(cx, ids!(stat_today)).set_text(
            cx,
            &Self::format_reading_duration(snapshot.today_reading_seconds),
        );
        controls.label(cx, ids!(stat_total)).set_text(
            cx,
            &Self::format_reading_duration(snapshot.total_reading_seconds),
        );
        controls.label(cx, ids!(stat_days)).set_text(
            cx,
            &if english {
                format!("{} days", snapshot.active_days)
            } else {
                format!("{} 天", snapshot.active_days)
            },
        );
        controls.label(cx, ids!(stat_books)).set_text(
            cx,
            &format!("{} / {}", snapshot.completed_books, snapshot.total_books),
        );

        let reading_values = snapshot
            .daily_reading
            .iter()
            .map(|day| day.duration_seconds as f64 / 60.0)
            .collect::<Vec<_>>();
        if let Some(mut chart) = controls
            .widget(cx, ids!(reading_chart))
            .borrow_mut::<StatsBars>()
        {
            chart.set_values(cx, reading_values);
        }
        let daily_peak = snapshot
            .daily_reading
            .iter()
            .map(|day| day.duration_seconds)
            .max()
            .unwrap_or(0);
        let total_duration = Self::format_reading_duration(
            snapshot
                .daily_reading
                .iter()
                .map(|day| day.duration_seconds)
                .sum(),
        );
        let peak_duration = Self::format_reading_duration(daily_peak);
        let reading_hint = if english {
            format!("7-day total {total_duration} · Daily peak {peak_duration}")
        } else {
            format!("7 天合计 {total_duration} · 单日最高 {peak_duration}")
        };
        controls
            .label(cx, ids!(reading_chart_hint))
            .set_text(cx, &reading_hint);
        for (index, day) in snapshot.daily_reading.iter().enumerate() {
            let label = if index + 1 == snapshot.daily_reading.len() {
                if english { "Today" } else { "今天" }.to_string()
            } else {
                day.date.get(5..).unwrap_or(&day.date).replace('-', "/")
            };
            let id = match index {
                0 => ids!(stat_day_0),
                1 => ids!(stat_day_1),
                2 => ids!(stat_day_2),
                3 => ids!(stat_day_3),
                4 => ids!(stat_day_4),
                5 => ids!(stat_day_5),
                _ => ids!(stat_day_6),
            };
            controls.label(cx, id).set_text(cx, &label);
        }

        if let Some(mut chart) = controls
            .widget(cx, ids!(vocab_chart))
            .borrow_mut::<StatsBars>()
        {
            chart.set_values(
                cx,
                vec![
                    snapshot.vocab_learning as f64,
                    snapshot.vocab_mastered as f64,
                    snapshot.total_reviews as f64,
                ],
            );
        }
        let vocab_hint = if english {
            format!(
                "Words {} · Learning {} · Mastered {} · Reviews {}",
                snapshot.vocab_total,
                snapshot.vocab_learning,
                snapshot.vocab_mastered,
                snapshot.total_reviews
            )
        } else {
            format!(
                "生词 {} · 学习中 {} · 已掌握 {} · 累计复习 {} 次",
                snapshot.vocab_total,
                snapshot.vocab_learning,
                snapshot.vocab_mastered,
                snapshot.total_reviews
            )
        };
        controls
            .label(cx, ids!(vocab_chart_hint))
            .set_text(cx, &vocab_hint);
        controls.label(cx, ids!(statistics_status)).set_text(
            cx,
            if english {
                "Statistics updated"
            } else {
                "统计已更新"
            },
        );
        controls.widget(cx, ids!(page_statistics)).redraw(cx);
    }

    pub(in crate::app) fn refresh_vocab_projection(&self, cx: &mut Cx) {
        let search = self.ui.text_input(cx, ids!(vocab_search));
        if search.text() != self.vocab.search {
            search.set_text(cx, &self.vocab.search);
        }
        let now_ms = readwise_core::vocab::fsrs::now_epoch_ms();
        let english = app_language() == AppLanguage::English;
        let query = self.vocab.search.trim().to_lowercase();
        let visible = self
            .vocab
            .entries
            .iter()
            .filter(|entry| self.vocab.filter.accepts(entry, now_ms))
            .filter(|entry| {
                query.is_empty()
                    || entry.word.to_lowercase().contains(&query)
                    || entry.lemma.to_lowercase().contains(&query)
                    || entry
                        .gloss
                        .as_deref()
                        .is_some_and(|gloss| gloss.to_lowercase().contains(&query))
                    || entry
                        .context_sentence
                        .as_deref()
                        .is_some_and(|context| context.to_lowercase().contains(&query))
            })
            .cloned()
            .collect::<Vec<_>>();
        let total = self.vocab.entries.len();
        let due = self
            .vocab
            .entries
            .iter()
            .filter(|entry| readwise_core::vocab::fsrs::is_due(entry, now_ms))
            .count();
        let learning = self
            .vocab
            .entries
            .iter()
            .filter(|entry| entry.status == "learning")
            .count();
        let mastered = total.saturating_sub(learning);
        let visible_count = visible.len();
        let known_count = DB_READY_COUNTS
            .read()
            .unwrap()
            .map(|(_, known)| known)
            .unwrap_or(0);
        VOCAB_VISIBLE.write().unwrap().replace(visible);
        let summary = Self::format_vocab_summary(
            total,
            due,
            learning,
            mastered,
            known_count,
            visible_count,
            english,
        );
        self.ui
            .label(cx, ids!(vocab_summary))
            .set_text(cx, &summary);
        for (button, filter) in [
            (
                self.ui.radio_button(cx, ids!(vocab_filter_all)),
                VocabFilter::All,
            ),
            (
                self.ui.radio_button(cx, ids!(vocab_filter_due)),
                VocabFilter::Due,
            ),
            (
                self.ui.radio_button(cx, ids!(vocab_filter_learning)),
                VocabFilter::Learning,
            ),
            (
                self.ui.radio_button(cx, ids!(vocab_filter_mastered)),
                VocabFilter::Mastered,
            ),
        ] {
            button.set_active(cx, self.vocab.filter == filter, Animate::No);
        }
        let accent = *PRONUNCIATION_ACCENT.read().unwrap();
        self.ui
            .button(cx, ids!(vocab_accent_toggle))
            .set_text(cx, accent.short_label(english));
        let group_cap = readwise_core::vocab::fsrs::DEFAULT_REVIEW_GROUP_SIZE;
        let start_label = if due > group_cap {
            if english {
                format!("Review ({group_cap} / {due})")
            } else {
                format!("开始复习 ({group_cap} / {due})")
            }
        } else if due > 0 {
            if english {
                format!("Review ({due})")
            } else {
                format!("开始复习 ({due})")
            }
        } else {
            let early = learning.min(group_cap);
            if english {
                format!("Practice Early ({early})")
            } else {
                format!("提前复习 ({early})")
            }
        };
        self.ui
            .button(cx, ids!(vocab_start_review))
            .set_text(cx, &start_label);
        self.ui
            .widget(cx, ids!(vocab_start_review))
            .set_visible(cx, learning > 0);
        let has_visible_entries = visible_count > 0;
        let empty_title = if total == 0 {
            if english {
                "Vocabulary is empty"
            } else {
                "生词本为空"
            }
            .to_string()
        } else if !query.is_empty() {
            if english {
                format!("No matches for “{}”", self.vocab.search.trim())
            } else {
                format!("没有找到“{}”", self.vocab.search.trim())
            }
        } else if english {
            format!("No words in {}", self.vocab.filter.label())
        } else {
            format!("“{}”中还没有单词", self.vocab.filter.label())
        };
        let empty_hint = if total == 0 {
            if english {
                "Select an English word in the reader and add it to Vocabulary."
            } else {
                "去阅读页选择一个英文单词加入生词本。"
            }
            .to_string()
        } else if english {
            format!("{total} words remain; adjust the search or filter.")
        } else {
            format!("生词本中仍有 {total} 个单词，请调整搜索或筛选条件。")
        };
        self.ui
            .label(cx, ids!(vocab_empty_title))
            .set_text(cx, &empty_title);
        self.ui
            .label(cx, ids!(vocab_empty_hint))
            .set_text(cx, &empty_hint);
        self.ui
            .widget(cx, ids!(vocab_empty))
            .set_visible(cx, !has_visible_entries);
        let vocab_widget = self.ui.widget(cx, ids!(vocab_list));
        vocab_widget.set_visible(cx, has_visible_entries);
        let list = vocab_widget.portal_list(cx, ids!(list));
        list.redraw(cx);
        vocab_widget.redraw(cx);
        self.ui.widget(cx, ids!(page_vocab)).redraw(cx);
    }

    pub(in crate::app) fn replace_vocab_entries(&mut self, cx: &mut Cx, entries: Vec<VocabEntry>) {
        self.vocab.entries = entries;
        self.refresh_vocab_projection(cx);
    }

    pub(in crate::app) fn set_vocab_status_hint(&self, cx: &mut Cx, message: &str) {
        let visible = !message.trim().is_empty();
        self.ui
            .widget(cx, ids!(vocab_status_hint))
            .set_visible(cx, visible);
        self.ui
            .label(cx, ids!(vocab_status_hint))
            .set_text(cx, message);
    }

    pub(in crate::app) fn set_vocab_filter(&mut self, cx: &mut Cx, filter: VocabFilter) {
        self.vocab.filter = filter;
        self.set_vocab_status_hint(cx, "");
        self.refresh_vocab_projection(cx);
    }

    pub(in crate::app) fn current_review_entry(&self) -> Option<VocabEntry> {
        let lemma = self.vocab.review_queue.get(self.vocab.review_index)?;
        self.vocab
            .entries
            .iter()
            .find(|entry| &entry.lemma == lemma)
            .cloned()
    }

    pub(in crate::app) fn start_next_vocab_review_group(&mut self, cx: &mut Cx) {
        let now_ms = readwise_core::vocab::fsrs::now_epoch_ms();
        let mut queue = readwise_core::vocab::fsrs::build_due_queue(&self.vocab.entries, now_ms);
        if queue.is_empty() {
            queue = readwise_core::vocab::fsrs::build_early_review_queue(&self.vocab.entries);
        }
        queue.truncate(readwise_core::vocab::fsrs::DEFAULT_REVIEW_GROUP_SIZE);
        self.start_vocab_review(cx, queue);
    }

    pub(in crate::app) fn start_vocab_review(&mut self, cx: &mut Cx, queue: Vec<String>) {
        let english = app_language() == AppLanguage::English;
        if self.vocab.review_pending {
            self.set_vocab_status_hint(
                cx,
                if english {
                    "Wait for the current review result to be saved"
                } else {
                    "请等待当前复习结果保存完成"
                },
            );
            return;
        }
        if queue.is_empty() {
            self.set_vocab_status_hint(
                cx,
                if english {
                    "No words are due for review"
                } else {
                    "当前没有需要复习的生词"
                },
            );
            return;
        }
        self.set_vocab_status_hint(cx, "");
        // Release keyboard focus from underlying PageVocab buttons (e.g. vocab_start_review)
        // so Space/Enter on the review stage never re-activates them on KeyUp.
        cx.set_key_focus(Area::Empty);
        self.vocab.review_round_size = queue.len();
        self.vocab.review_round_completed = 0;
        self.vocab.review_round_mastered = 0;
        self.vocab.review_round_done = false;
        self.vocab.review_queue = queue;
        self.vocab.review_index = 0;
        self.vocab.review_revealed = false;
        self.vocab.review_pending = false;
        self.sync_vocab_review_stage_layout(cx);
        self.show_vocab_review_card(cx);
    }

    pub(in crate::app) fn set_vocab_review_progress_display(
        &self,
        cx: &mut Cx,
        text: &str,
        ratio: f32,
    ) {
        self.ui
            .label(cx, ids!(vocab_review_progress))
            .set_text(cx, text);
        self.ui
            .label(cx, ids!(vocab_review_progress_m))
            .set_text(cx, text);
        for bar_id in [
            id!(vocab_review_progress_bar),
            id!(vocab_review_progress_bar_m),
        ] {
            if let Some(mut bar) = self
                .ui
                .widget(cx, &[bar_id])
                .borrow_mut::<VocabReviewProgressBar>()
            {
                bar.set_progress(cx, ratio);
            }
        }
    }

    pub(in crate::app) fn sync_vocab_review_rating_labels(&self, cx: &mut Cx) {
        let Some(entry) = self.current_review_entry() else {
            return;
        };
        let english = app_language() == AppLanguage::English;
        let compact = self.nav.compact_layout;
        let now_ms = readwise_core::vocab::fsrs::now_epoch_ms();
        let card = readwise_core::vocab::fsrs::FsrsCard::from_entry(&entry);
        let previews = readwise_core::vocab::fsrs::preview_intervals(&card, now_ms, english);
        for (button_id, (rating, interval)) in [
            (id!(vocab_review_again), &previews[0]),
            (id!(vocab_review_hard), &previews[1]),
            (id!(vocab_review_good), &previews[2]),
            (id!(vocab_review_easy), &previews[3]),
        ] {
            let label = if compact {
                format!("{}·{}", rating.label(english), interval)
            } else {
                format!("{} · {}", rating.label(english), interval)
            };
            self.ui.button(cx, &[button_id]).set_text(cx, &label);
        }
    }

    pub(in crate::app) fn sync_vocab_review_stage_layout(&self, cx: &mut Cx) {
        let compact = self.nav.compact_layout;
        let english = app_language() == AppLanguage::English;
        let insets = self.nav.safe_area_insets;
        let side_pad = if compact { 14.0 } else { 24.0 };
        self.ui
            .widget(cx, ids!(vocab_review_progress_col))
            .set_visible(cx, !compact);
        self.ui
            .widget(cx, ids!(vocab_review_top_filler))
            .set_visible(cx, compact);
        self.ui
            .widget(cx, ids!(vocab_review_progress_mobile))
            .set_visible(cx, compact);
        self.ui.button(cx, ids!(vocab_review_close)).set_text(
            cx,
            if compact {
                if english { "← Back" } else { "← 返回" }
            } else {
                tr("back_to_vocab_arrow")
            },
        );
        if let Some(mut topbar) = self.ui.view(cx, ids!(vocab_review_topbar)).borrow_mut() {
            topbar.layout.padding = Inset {
                left: side_pad + insets.left,
                right: side_pad + insets.right,
                top: if compact {
                    insets.top.max(12.0) + 6.0
                } else {
                    18.0
                },
                bottom: if compact { 6.0 } else { 10.0 },
            };
        }
        if let Some(mut scroll) = self.ui.view(cx, ids!(vocab_review_scroll)).borrow_mut() {
            scroll.layout.padding = Inset {
                left: side_pad + insets.left,
                right: side_pad + insets.right,
                top: if compact { 10.0 } else { 44.0 },
                bottom: if compact {
                    insets.bottom.max(16.0)
                } else {
                    24.0
                },
            };
        }
        if let Some(mut card) = self.ui.view(cx, ids!(vocab_review_panel)).borrow_mut() {
            card.layout.padding = if compact {
                Inset {
                    left: 16.0,
                    right: 16.0,
                    top: 18.0,
                    bottom: 18.0,
                }
            } else {
                Inset {
                    left: 28.0,
                    right: 28.0,
                    top: 26.0,
                    bottom: 24.0,
                }
            };
        }
        if let Some(mut veil) = self
            .ui
            .widget(cx, ids!(vocab_review_answer_box))
            .borrow_mut::<VocabGlossVeil>()
        {
            veil.view.walk.height = Size::Fixed(if compact { 96.0 } else { 112.0 });
        }
        if let Some(mut actions) = self.ui.view(cx, ids!(vocab_review_actions)).borrow_mut() {
            actions.layout.spacing = if compact { 5.0 } else { 9.0 };
        }
        let rating_h = 38.0;
        let rating_pad = if compact {
            Inset {
                left: 3.0,
                right: 3.0,
                top: 0.0,
                bottom: 0.0,
            }
        } else {
            Inset {
                left: 8.0,
                right: 8.0,
                top: 0.0,
                bottom: 0.0,
            }
        };
        let rating_font: f32 = if compact { 10.0 } else { 12.0 };
        for id in [
            id!(vocab_review_again),
            id!(vocab_review_hard),
            id!(vocab_review_good),
            id!(vocab_review_easy),
        ] {
            let mut btn = self.ui.widget(cx, &[id]);
            script_apply_eval!(cx, btn, {
                height: #(rating_h)
                padding: #(rating_pad)
                draw_text +: { text_style +: { font_size: #(rating_font) } }
            });
        }
        let mut reveal_btn = self.ui.widget(cx, ids!(vocab_review_reveal));
        let reveal_w = if compact { Size::fill() } else { Size::fit() };
        let reveal_h = if compact { 42.0 } else { 38.0 };
        script_apply_eval!(cx, reveal_btn, {
            width: #(reveal_w)
            height: #(reveal_h)
        });
        self.sync_vocab_review_rating_labels(cx);
        self.ui
            .widget(cx, ids!(vocab_review_shortcut_hint))
            .set_visible(cx, !compact);
    }

    pub(in crate::app) fn sync_vocab_auto_speak_button(&self, cx: &mut Cx) {
        let english = app_language() == AppLanguage::English;
        let enabled = VOCAB_AUTO_SPEAK.load(Ordering::Relaxed);
        let label = match (enabled, english) {
            (true, false) => "自动发音：开",
            (false, false) => "自动发音：关",
            (true, true) => "Auto-Speak: On",
            (false, true) => "Auto-Speak: Off",
        };
        self.ui
            .button(cx, ids!(vocab_review_auto_speak))
            .set_text(cx, label);
    }

    pub(in crate::app) fn sync_pronunciation_accent_labels(&self, cx: &mut Cx) {
        let english = app_language() == AppLanguage::English;
        let label = PRONUNCIATION_ACCENT
            .read()
            .unwrap()
            .short_label(english);
        self.ui
            .button(cx, ids!(vocab_accent_toggle))
            .set_text(cx, label);
        self.ui
            .button(cx, ids!(vocab_review_accent_toggle))
            .set_text(cx, label);
        self.ui
            .button(cx, ids!(card_accent_btn))
            .set_text(cx, label);
    }

    pub(in crate::app) fn toggle_pronunciation_accent(&self, cx: &mut Cx) -> PronunciationAccent {
        let next = {
            let mut guard = PRONUNCIATION_ACCENT.write().unwrap();
            *guard = guard.toggle();
            *guard
        };
        self.sync_pronunciation_accent_labels(cx);
        spawn_save_pronunciation_accent(next);
        next
    }

    pub(in crate::app) fn show_vocab_review_round_complete(&mut self, cx: &mut Cx) {
        let english = app_language() == AppLanguage::English;
        let total = self.vocab.review_round_size.max(1);
        let mastered = self.vocab.review_round_mastered;
        let now_ms = readwise_core::vocab::fsrs::now_epoch_ms();
        let remaining_due = self
            .vocab
            .entries
            .iter()
            .filter(|entry| readwise_core::vocab::fsrs::is_due(entry, now_ms))
            .count();
        let remaining_learning = self
            .vocab
            .entries
            .iter()
            .filter(|entry| entry.status == "learning")
            .count();
        let next_group_size = if remaining_due > 0 {
            remaining_due.min(readwise_core::vocab::fsrs::DEFAULT_REVIEW_GROUP_SIZE)
        } else {
            remaining_learning.min(readwise_core::vocab::fsrs::DEFAULT_REVIEW_GROUP_SIZE)
        };

        self.vocab.review_queue.clear();
        self.vocab.review_index = 0;
        self.vocab.review_revealed = false;
        self.vocab.review_pending = false;
        self.vocab.review_round_done = true;

        let top_progress = if english {
            format!("Group Complete · {total} / {total}")
        } else {
            format!("本组完成 · {total} / {total}")
        };
        self.set_vocab_review_progress_display(cx, &top_progress, 1.0);

        let title = if english {
            format!("Completed {total} words ✓")
        } else {
            format!("本组 {total} 词复习完成 ✓")
        };
        let summary = if remaining_due > 0 {
            if english {
                format!("Mastered {mastered} in this group · {remaining_due} due remaining")
            } else {
                format!("本组新掌握 {mastered} 词 · 还有 {remaining_due} 词待复习")
            }
        } else if english {
            format!("Mastered {mastered} in this group · All due words cleared!")
        } else {
            format!("本组新掌握 {mastered} 词 · 今日待复习词已全部清零")
        };
        self.ui
            .label(cx, ids!(vocab_review_done_title))
            .set_text(cx, &title);
        self.ui
            .label(cx, ids!(vocab_review_done_summary))
            .set_text(cx, &summary);
        let next_label = if remaining_due > 0 {
            if english {
                format!("Next Group ({next_group_size})")
            } else {
                format!("继续下一组 ({next_group_size})")
            }
        } else if english {
            format!("Practice More ({next_group_size})")
        } else {
            format!("再练一组 ({next_group_size})")
        };
        self.ui
            .button(cx, ids!(vocab_review_next_group))
            .set_text(cx, &next_label);
        self.ui
            .widget(cx, ids!(vocab_review_next_group))
            .set_visible(cx, next_group_size > 0);
        self.ui
            .widget(cx, ids!(vocab_review_card_body))
            .set_visible(cx, false);
        self.ui
            .widget(cx, ids!(vocab_review_done_box))
            .set_visible(cx, true);
        self.ui
            .widget(cx, ids!(vocab_review_stage))
            .set_visible(cx, true);
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn show_vocab_review_card(&mut self, cx: &mut Cx) {
        let english = app_language() == AppLanguage::English;
        let Some(entry) = self.current_review_entry() else {
            self.show_vocab_review_round_complete(cx);
            return;
        };
        let total = self.vocab.review_round_size.max(1);
        let current_step = (self.vocab.review_round_completed + 1).min(total);
        let top_progress = if english {
            format!("Group {current_step} / {total}")
        } else {
            format!("本组复习 {current_step} / {total}")
        };
        self.set_vocab_review_progress_display(
            cx,
            &top_progress,
            (self.vocab.review_round_completed as f32) / (total as f32),
        );
        self.sync_vocab_auto_speak_button(cx);
        self.sync_pronunciation_accent_labels(cx);
        self.ui
            .label(cx, ids!(vocab_review_word))
            .set_text(cx, &entry.word);

        let dict_content = crate::reader_word_card::content(
            &entry.word,
            &entry.lemma,
            entry.gloss.as_deref().unwrap_or(""),
        );
        self.ui
            .label(cx, ids!(vocab_review_phonetic))
            .set_text(cx, &dict_content.phonetic);
        self.ui
            .widget(cx, ids!(vocab_review_phonetic))
            .set_visible(cx, !dict_content.phonetic.is_empty());

        let has_source = entry
            .book_title
            .as_deref()
            .is_some_and(|title| !title.trim().is_empty());
        self.ui
            .widget(cx, ids!(vocab_review_source_row))
            .set_visible(cx, has_source);
        if let Some(title) = entry.book_title.as_deref().filter(|t| !t.trim().is_empty()) {
            let source_text = if english {
                format!("From: {title}")
            } else {
                format!("出自：{title}")
            };
            self.ui
                .label(cx, ids!(vocab_review_book_source))
                .set_text(cx, &source_text);
            let can_open = entry.book_id.as_deref().is_some_and(|book_id| {
                SHELF.read().unwrap().iter().any(|item| item.id == book_id)
            });
            self.ui
                .widget(cx, ids!(vocab_review_open_book))
                .set_visible(cx, can_open);
        }

        let context_raw = entry
            .context_sentence
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        self.ui
            .widget(cx, ids!(vocab_review_context_box))
            .set_visible(cx, context_raw.is_some());
        if let Some(sentence) = context_raw {
            let context_display = readwise_core::vocab::fsrs::highlight_word_in_sentence(
                sentence,
                &entry.word,
                &entry.lemma,
            );
            self.ui
                .label(cx, ids!(vocab_review_context))
                .set_text(cx, &context_display);
            self.ui
                .widget(cx, ids!(vocab_review_speak_sentence))
                .set_visible(cx, true);
        } else {
            self.ui.label(cx, ids!(vocab_review_context)).set_text(cx, "");
            self.ui
                .widget(cx, ids!(vocab_review_speak_sentence))
                .set_visible(cx, false);
        }

        // Snap the diagonal-hatch veil back to opaque BEFORE updating the gloss text
        // so the next card's answer never flashes for a frame.
        self.ui
            .view(cx, ids!(vocab_review_gloss_scroll))
            .set_scroll_pos(cx, DVec2::default());
        if let Some(mut veil) = self
            .ui
            .widget(cx, ids!(vocab_review_answer_box))
            .borrow_mut::<VocabGlossVeil>()
        {
            veil.reset_hidden(cx);
        }

        let saved_gloss = entry
            .gloss
            .as_deref()
            .map(str::trim)
            .filter(|gloss| !gloss.is_empty());
        let gloss_display = if let Some(gloss) = saved_gloss {
            gloss.to_string()
        } else if !dict_content.senses.is_empty() {
            dict_content
                .senses
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("；")
        } else if english {
            "No definition yet".to_string()
        } else {
            "暂无释义".to_string()
        };
        self.ui
            .label(cx, ids!(vocab_review_gloss))
            .set_text(cx, &gloss_display);

        self.sync_vocab_review_rating_labels(cx);

        self.vocab.review_revealed = false;
        self.vocab.review_round_done = false;
        self.ui
            .widget(cx, ids!(vocab_review_card_body))
            .set_visible(cx, true);
        self.ui
            .widget(cx, ids!(vocab_review_done_box))
            .set_visible(cx, false);
        self.ui
            .widget(cx, ids!(vocab_review_stage))
            .set_visible(cx, true);
        self.ui
            .widget(cx, ids!(vocab_review_gloss))
            .set_visible(cx, true);
        self.ui
            .widget(cx, ids!(vocab_review_reveal))
            .set_visible(cx, true);
        for id in [
            id!(vocab_review_again),
            id!(vocab_review_hard),
            id!(vocab_review_good),
            id!(vocab_review_easy),
        ] {
            self.ui.widget(cx, &[id]).set_visible(cx, false);
        }
        if VOCAB_AUTO_SPEAK.load(Ordering::Relaxed) {
            speak_text(entry.word);
        }
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn reveal_vocab_review(&mut self, cx: &mut Cx) {
        self.vocab.review_revealed = true;
        self.ui
            .widget(cx, ids!(vocab_review_gloss))
            .set_visible(cx, true);
        if let Some(mut veil) = self
            .ui
            .widget(cx, ids!(vocab_review_answer_box))
            .borrow_mut::<VocabGlossVeil>()
        {
            veil.start_dissolve(cx);
        }
        self.ui
            .widget(cx, ids!(vocab_review_reveal))
            .set_visible(cx, false);
        for id in [
            id!(vocab_review_again),
            id!(vocab_review_hard),
            id!(vocab_review_good),
            id!(vocab_review_easy),
        ] {
            self.ui.widget(cx, &[id]).set_visible(cx, true);
        }
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn submit_vocab_review_fsrs(
        &mut self,
        cx: &mut Cx,
        rating: readwise_core::vocab::fsrs::FsrsRating,
    ) {
        if self.vocab.review_pending {
            return;
        }
        let Some(entry) = self.current_review_entry() else {
            return;
        };
        // Keep the rating buttons visible while the background DB write finishes
        // (`review_pending` already ignores duplicate clicks) so `vocab_review_actions`
        // never collapses to 0 height and causes the card bottom to jump upward.
        self.vocab.review_pending = true;
        let _ = cx;
        spawn_review_vocab_fsrs(entry.lemma, rating);
    }

    pub(in crate::app) fn advance_vocab_review(&mut self, cx: &mut Cx, requeue_again: bool) {
        self.vocab.review_pending = false;
        self.vocab.review_revealed = false;
        if requeue_again {
            if let Some(lemma) = self.vocab.review_queue.get(self.vocab.review_index).cloned() {
                let tail = &self.vocab.review_queue[(self.vocab.review_index + 1)..];
                if !tail.iter().any(|item| item == &lemma) {
                    let insert_at =
                        (self.vocab.review_index + 3).min(self.vocab.review_queue.len());
                    self.vocab.review_queue.insert(insert_at, lemma);
                }
            }
        } else {
            self.vocab.review_round_completed =
                (self.vocab.review_round_completed + 1).min(self.vocab.review_round_size);
        }
        self.vocab.review_index += 1;
        self.show_vocab_review_card(cx);
    }

    pub(in crate::app) fn finish_vocab_review(&mut self, cx: &mut Cx, message: &str) {
        self.vocab.review_queue.clear();
        self.vocab.review_index = 0;
        self.vocab.review_round_size = 0;
        self.vocab.review_round_completed = 0;
        self.vocab.review_round_mastered = 0;
        self.vocab.review_round_done = false;
        self.vocab.review_revealed = false;
        self.vocab.review_pending = false;
        self.ui
            .widget(cx, ids!(vocab_review_stage))
            .set_visible(cx, false);
        self.set_vocab_status_hint(cx, message);
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn handle_vocab_review_key_down(
        &mut self,
        cx: &mut Cx,
        ke: &KeyEvent,
    ) -> bool {
        if !self.vocab.is_review_stage_open() {
            return false;
        }
        if self.vocab.review_pending || ke.modifiers.logo || ke.modifiers.control || ke.modifiers.alt
        {
            return false;
        }
        if self.vocab.review_round_done {
            return match ke.key_code {
                KeyCode::Escape => {
                    self.finish_vocab_review(cx, "");
                    true
                }
                KeyCode::ReturnKey | KeyCode::Space => {
                    if self.ui.widget(cx, ids!(vocab_review_next_group)).visible() {
                        self.start_next_vocab_review_group(cx);
                    } else {
                        self.finish_vocab_review(cx, "");
                    }
                    true
                }
                _ => false,
            };
        }
        use readwise_core::vocab::fsrs::FsrsRating;
        match ke.key_code {
            KeyCode::Escape => {
                self.finish_vocab_review(cx, "");
                true
            }
            KeyCode::Space | KeyCode::ReturnKey if !self.vocab.review_revealed => {
                self.reveal_vocab_review(cx);
                true
            }
            KeyCode::Key1 if self.vocab.review_revealed => {
                self.submit_vocab_review_fsrs(cx, FsrsRating::Again);
                true
            }
            KeyCode::Key2 if self.vocab.review_revealed => {
                self.submit_vocab_review_fsrs(cx, FsrsRating::Hard);
                true
            }
            KeyCode::Key3 if self.vocab.review_revealed => {
                self.submit_vocab_review_fsrs(cx, FsrsRating::Good);
                true
            }
            KeyCode::Key4 if self.vocab.review_revealed => {
                self.submit_vocab_review_fsrs(cx, FsrsRating::Easy);
                true
            }
            KeyCode::KeyP | KeyCode::KeyS => {
                if let Some(entry) = self.current_review_entry() {
                    speak_text(entry.word);
                }
                true
            }
            KeyCode::KeyE => {
                if let Some(sentence) = self
                    .current_review_entry()
                    .and_then(|entry| entry.context_sentence)
                    .filter(|s| !s.trim().is_empty())
                {
                    speak_text(sentence);
                }
                true
            }
            _ => false,
        }
    }

    pub(in crate::app) fn handle_statistics_action(
        &mut self,
        cx: &mut Cx,
        statistics_action: &StatisticsAction,
    ) {
        match statistics_action {
            StatisticsAction::Loaded(snapshot) => {
                *PROFILE_STATISTICS.write().unwrap() = Some(snapshot.clone());
                self.apply_statistics(cx, snapshot);
            }
            StatisticsAction::Error(error) => {
                self.ui.label(cx, ids!(profile_status)).set_text(cx, error);
                self.ui.label(cx, ids!(statistics_status)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Failed to load statistics: {error}")
                    } else {
                        format!("统计加载失败：{error}")
                    },
                )
            }
        }
    }

    pub(in crate::app) fn handle_vocab_action(&mut self, cx: &mut Cx, vocab: &VocabAction) {
        match vocab {
            VocabAction::Loaded(entries) => {
                self.replace_vocab_entries(cx, entries.clone());
                self.set_vocab_status_hint(cx, "");
            }
            VocabAction::Updated {
                entries,
                reviewed_lemma,
                mastered_lemma,
                requeue_again,
                next_interval_ms,
            } => {
                self.replace_vocab_entries(cx, entries.clone());
                let english = app_language() == AppLanguage::English;
                if let Some(lemma) = mastered_lemma {
                    if reviewed_lemma.is_some() {
                        self.vocab.review_round_mastered += 1;
                    }
                    let updated_book = CURRENT_BOOK.write().unwrap().as_mut().map(|book| {
                        book.mark_word_known(lemma);
                    });
                    if updated_book.is_some() {
                        self.hide_current_word_gloss(cx, lemma);
                    }
                    let msg = if english {
                        format!("“{lemma}” mastered — inline glosses will now stay hidden ✓")
                    } else {
                        format!("「{lemma}」已达到掌握标准，阅读时将自动隐藏注音 ✓")
                    };
                    self.set_vocab_status_hint(cx, &msg);
                } else if let Some(interval_ms) = next_interval_ms {
                    let span = readwise_core::vocab::fsrs::format_interval(*interval_ms, english);
                    let msg = if *requeue_again {
                        if english {
                            format!("Re-queued in this session · Next review in {span}")
                        } else {
                            format!("已加入本轮稍后重测 · 下次计划 {span}后")
                        }
                    } else if english {
                        format!("Scheduled next review in {span}")
                    } else {
                        format!("已安排下次复习：{span}后")
                    };
                    self.set_vocab_status_hint(cx, &msg);
                } else {
                    self.set_vocab_status_hint(cx, "");
                }
                let is_current_review = reviewed_lemma.as_ref().is_some_and(|lemma| {
                    self.vocab
                        .review_queue
                        .get(self.vocab.review_index)
                        .is_some_and(|current| current == lemma)
                });
                if is_current_review {
                    self.advance_vocab_review(cx, *requeue_again);
                }
            }
            VocabAction::Removed { entries } => {
                let was_reviewing = !self.vocab.review_queue.is_empty();
                let current_lemma = self
                    .vocab
                    .review_queue
                    .get(self.vocab.review_index)
                    .cloned();
                self.replace_vocab_entries(cx, entries.clone());
                self.vocab
                    .review_queue
                    .retain(|lemma| self.vocab.entries.iter().any(|entry| &entry.lemma == lemma));
                if let Some(current_lemma) = current_lemma {
                    self.vocab.review_index = self
                        .vocab
                        .review_queue
                        .iter()
                        .position(|lemma| lemma == &current_lemma)
                        .unwrap_or_else(|| {
                            self.vocab
                                .review_index
                                .min(self.vocab.review_queue.len().saturating_sub(1))
                        });
                }
                if was_reviewing {
                    if self.vocab.review_queue.is_empty() {
                        self.finish_vocab_review(cx, "");
                    } else {
                        self.show_vocab_review_card(cx);
                    }
                } else {
                    self.set_vocab_status_hint(cx, "");
                }
            }
            VocabAction::Error(error) => {
                self.vocab.review_pending = false;
                if !self.vocab.review_queue.is_empty() {
                    self.show_vocab_review_card(cx);
                }
                self.set_vocab_status_hint(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Vocabulary operation failed: {error}")
                    } else {
                        format!("生词本操作失败：{error}")
                    },
                );
            }
        }
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn handle_vocab_list_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        let vocab_list = controls
            .widget(cx, ids!(vocab_list))
            .portal_list(cx, ids!(list));
        for (item_id, item) in vocab_list.items_with_actions(actions) {
            let entry = VOCAB_VISIBLE
                .read()
                .unwrap()
                .entry_for_item_id(item_id)
                .cloned();
            let Some(entry) = entry else { continue };
            if item.button(cx, ids!(vocab_speak)).clicked(actions) {
                speak_text(entry.word.clone());
            }
            if item.button(cx, ids!(vocab_review)).clicked(actions) {
                self.start_vocab_review(cx, vec![entry.lemma.clone()]);
            }
            if item.button(cx, ids!(vocab_toggle)).clicked(actions) {
                let status = if entry.status == "mastered" {
                    "learning"
                } else {
                    "mastered"
                };
                spawn_set_vocab_status(entry.lemma.clone(), status);
            }
            if item.button(cx, ids!(vocab_remove)).clicked(actions) {
                spawn_remove_vocab(entry.lemma.clone());
            }
        }
    }

    pub(in crate::app) fn handle_vocab_review_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if let Some(search) = controls.text_input(cx, ids!(vocab_search)).changed(actions) {
            self.vocab.search = search;
            self.refresh_vocab_projection(cx);
        }
        if let Some(index) = controls
            .radio_button_set(
                cx,
                ids_array!(
                    vocab_filter_all,
                    vocab_filter_due,
                    vocab_filter_learning,
                    vocab_filter_mastered
                ),
            )
            .selected(cx, actions)
        {
            self.set_vocab_filter(cx, VocabFilter::from_index(index));
        }
        if controls
            .button(cx, ids!(vocab_accent_toggle))
            .clicked(actions)
            || controls
                .button(cx, ids!(vocab_review_accent_toggle))
                .clicked(actions)
        {
            self.toggle_pronunciation_accent(cx);
            if let Some(entry) = self.current_review_entry() {
                speak_text(entry.word);
            }
        }
        if !self.vocab.is_review_stage_open()
            && controls
                .button(cx, ids!(vocab_start_review))
                .clicked(actions)
        {
            self.start_next_vocab_review_group(cx);
        }
        if controls
            .button(cx, ids!(vocab_review_next_group))
            .clicked(actions)
        {
            self.start_next_vocab_review_group(cx);
        }
        if controls
            .button(cx, ids!(vocab_review_done_back))
            .clicked(actions)
        {
            self.finish_vocab_review(cx, "");
        }
        if controls
            .button(cx, ids!(vocab_review_auto_speak))
            .clicked(actions)
        {
            let next = !VOCAB_AUTO_SPEAK.load(Ordering::Relaxed);
            VOCAB_AUTO_SPEAK.store(next, Ordering::Relaxed);
            self.sync_vocab_auto_speak_button(cx);
            spawn_save_vocab_auto_speak(next);
        }
        let answer_box_uid = controls.widget(cx, ids!(vocab_review_answer_box)).widget_uid();
        if matches!(
            actions.find_widget_action(answer_box_uid).cast(),
            VocabVeilAction::RevealRequested
        ) && !self.vocab.review_revealed
        {
            self.reveal_vocab_review(cx);
        }
        if controls
            .button(cx, ids!(vocab_review_reveal))
            .clicked(actions)
        {
            self.reveal_vocab_review(cx);
        }
        if controls
            .button(cx, ids!(vocab_review_again))
            .clicked(actions)
        {
            self.submit_vocab_review_fsrs(cx, readwise_core::vocab::fsrs::FsrsRating::Again);
        }
        if controls
            .button(cx, ids!(vocab_review_hard))
            .clicked(actions)
        {
            self.submit_vocab_review_fsrs(cx, readwise_core::vocab::fsrs::FsrsRating::Hard);
        }
        if controls
            .button(cx, ids!(vocab_review_good))
            .clicked(actions)
        {
            self.submit_vocab_review_fsrs(cx, readwise_core::vocab::fsrs::FsrsRating::Good);
        }
        if controls
            .button(cx, ids!(vocab_review_easy))
            .clicked(actions)
        {
            self.submit_vocab_review_fsrs(cx, readwise_core::vocab::fsrs::FsrsRating::Easy);
        }
        if controls
            .button(cx, ids!(vocab_review_speak))
            .clicked(actions)
        {
            if let Some(entry) = self.current_review_entry() {
                speak_text(entry.word);
            }
        }
        if controls
            .button(cx, ids!(vocab_review_speak_sentence))
            .clicked(actions)
        {
            if let Some(sentence) = self
                .current_review_entry()
                .and_then(|entry| entry.context_sentence)
                .filter(|s| !s.trim().is_empty())
            {
                speak_text(sentence);
            }
        }
        if controls
            .button(cx, ids!(vocab_review_open_book))
            .clicked(actions)
        {
            if let Some(book_id) = self
                .current_review_entry()
                .and_then(|entry| entry.book_id)
            {
                let target = SHELF
                    .read()
                    .unwrap()
                    .iter()
                    .find(|item| item.id == book_id)
                    .cloned();
                if let Some(book) = target {
                    self.finish_vocab_review(cx, "");
                    self.open_book_for_reading(cx, book);
                }
            }
        }
        if controls
            .button(cx, ids!(vocab_review_close))
            .clicked(actions)
        {
            self.finish_vocab_review(cx, "");
        }
    }
}
