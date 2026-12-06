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
        let english = app_language() == AppLanguage::English;
        let query = self.vocab.search.trim().to_lowercase();
        let visible = self
            .vocab
            .entries
            .iter()
            .filter(|entry| self.vocab.filter.accepts(entry))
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
            learning,
            mastered,
            known_count,
            visible_count,
            english,
        );
        self.ui
            .label(cx, ids!(vocab_summary))
            .set_text(cx, &summary);
        self.ui.label(cx, ids!(vocab_filter_hint)).set_text(
            cx,
            &if english {
                format!("Filter: {}", self.vocab.filter.label())
            } else {
                format!("当前筛选：{}", self.vocab.filter.label())
            },
        );
        for (button, filter) in [
            (
                self.ui.radio_button(cx, ids!(vocab_filter_all)),
                VocabFilter::All,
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

    pub(in crate::app) fn set_vocab_filter(&mut self, cx: &mut Cx, filter: VocabFilter) {
        self.vocab.filter = filter;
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

    pub(in crate::app) fn start_vocab_review(&mut self, cx: &mut Cx, queue: Vec<String>) {
        let english = app_language() == AppLanguage::English;
        if self.vocab.review_pending {
            self.ui.label(cx, ids!(vocab_status_hint)).set_text(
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
            self.ui.label(cx, ids!(vocab_status_hint)).set_text(
                cx,
                if english {
                    "No words are due for review"
                } else {
                    "当前没有需要复习的生词"
                },
            );
            return;
        }
        self.vocab.review_queue = queue;
        self.vocab.review_index = 0;
        self.vocab.review_pending = false;
        self.show_vocab_review_card(cx);
    }

    pub(in crate::app) fn show_vocab_review_card(&mut self, cx: &mut Cx) {
        let english = app_language() == AppLanguage::English;
        let Some(entry) = self.current_review_entry() else {
            self.finish_vocab_review(
                cx,
                if english {
                    "Review complete ✓"
                } else {
                    "本轮复习完成 ✓"
                },
            );
            return;
        };
        let progress = if english {
            format!(
                "Review {}/{} · Reviewed {} times",
                self.vocab.review_index + 1,
                self.vocab.review_queue.len(),
                entry.review_count
            )
        } else {
            format!(
                "复习 {}/{} · 此前复习 {} 次",
                self.vocab.review_index + 1,
                self.vocab.review_queue.len(),
                entry.review_count
            )
        };
        self.ui
            .label(cx, ids!(vocab_review_progress))
            .set_text(cx, &progress);
        self.ui
            .label(cx, ids!(vocab_review_word))
            .set_text(cx, &entry.word);
        self.ui.label(cx, ids!(vocab_review_context)).set_text(
            cx,
            entry.context_sentence.as_deref().unwrap_or(if english {
                "Recall the meaning before revealing the definition."
            } else {
                "先回忆含义，再显示释义。"
            }),
        );
        self.ui.label(cx, ids!(vocab_review_gloss)).set_text(
            cx,
            entry
                .gloss
                .as_deref()
                .filter(|gloss| !gloss.trim().is_empty())
                .unwrap_or(if english {
                    "No definition yet"
                } else {
                    "暂无释义"
                }),
        );
        self.ui
            .widget(cx, ids!(vocab_review_panel))
            .set_visible(cx, true);
        self.ui
            .widget(cx, ids!(vocab_review_gloss))
            .set_visible(cx, false);
        self.ui
            .widget(cx, ids!(vocab_review_reveal))
            .set_visible(cx, true);
        self.ui
            .widget(cx, ids!(vocab_review_again))
            .set_visible(cx, false);
        self.ui
            .widget(cx, ids!(vocab_review_known))
            .set_visible(cx, false);
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn reveal_vocab_review(&self, cx: &mut Cx) {
        self.ui
            .widget(cx, ids!(vocab_review_gloss))
            .set_visible(cx, true);
        self.ui
            .widget(cx, ids!(vocab_review_reveal))
            .set_visible(cx, false);
        self.ui
            .widget(cx, ids!(vocab_review_again))
            .set_visible(cx, true);
        self.ui
            .widget(cx, ids!(vocab_review_known))
            .set_visible(cx, true);
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn submit_vocab_review(&mut self, cx: &mut Cx, status: &'static str) {
        if self.vocab.review_pending {
            return;
        }
        let Some(entry) = self.current_review_entry() else {
            return;
        };
        self.vocab.review_pending = true;
        self.ui
            .widget(cx, ids!(vocab_review_again))
            .set_visible(cx, false);
        self.ui
            .widget(cx, ids!(vocab_review_known))
            .set_visible(cx, false);
        self.ui.label(cx, ids!(vocab_status_hint)).set_text(
            cx,
            if app_language() == AppLanguage::English {
                "Saving review result…"
            } else {
                "正在记录复习结果…"
            },
        );
        spawn_review_vocab(entry.lemma, status);
    }

    pub(in crate::app) fn advance_vocab_review(&mut self, cx: &mut Cx) {
        self.vocab.review_pending = false;
        self.vocab.review_index += 1;
        self.show_vocab_review_card(cx);
    }

    pub(in crate::app) fn finish_vocab_review(&mut self, cx: &mut Cx, message: &str) {
        self.vocab.review_queue.clear();
        self.vocab.review_index = 0;
        self.vocab.review_pending = false;
        self.ui
            .widget(cx, ids!(vocab_review_panel))
            .set_visible(cx, false);
        self.ui
            .label(cx, ids!(vocab_status_hint))
            .set_text(cx, message);
        self.ui.redraw(cx);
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
                self.ui.label(cx, ids!(vocab_status_hint)).set_text(
                    cx,
                    if app_language() == AppLanguage::English {
                        "Vocabulary loaded"
                    } else {
                        "生词本已加载"
                    },
                );
            }
            VocabAction::Updated {
                entries,
                message,
                reviewed_lemma,
                mastered_lemma,
            } => {
                self.replace_vocab_entries(cx, entries.clone());
                if let Some(lemma) = mastered_lemma {
                    let updated_book = CURRENT_BOOK.write().unwrap().as_mut().map(|book| {
                        book.mark_word_known(lemma);
                    });
                    if updated_book.is_some() {
                        self.hide_current_word_gloss(cx, lemma);
                    }
                }
                self.ui
                    .label(cx, ids!(vocab_status_hint))
                    .set_text(cx, message);
                let is_current_review = reviewed_lemma.as_ref().is_some_and(|lemma| {
                    self.vocab
                        .review_queue
                        .get(self.vocab.review_index)
                        .is_some_and(|current| current == lemma)
                });
                if is_current_review {
                    self.advance_vocab_review(cx);
                }
            }
            VocabAction::Removed { entries, message } => {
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
                        self.finish_vocab_review(
                            cx,
                            if app_language() == AppLanguage::English {
                                "Review ended"
                            } else {
                                "本轮复习已结束"
                            },
                        );
                    } else {
                        self.show_vocab_review_card(cx);
                    }
                }
                self.ui
                    .label(cx, ids!(vocab_status_hint))
                    .set_text(cx, message);
            }
            VocabAction::Error(error) => {
                self.vocab.review_pending = false;
                if !self.vocab.review_queue.is_empty() {
                    self.show_vocab_review_card(cx);
                }
                self.ui.label(cx, ids!(vocab_status_hint)).set_text(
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
                controls.label(cx, ids!(vocab_status_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Speaking {}…", entry.word)
                    } else {
                        format!("正在朗读 {}…", entry.word)
                    },
                );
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
                controls.label(cx, ids!(vocab_status_hint)).set_text(
                    cx,
                    localized("正在更新学习状态…", "Updating learning status…"),
                );
                spawn_set_vocab_status(entry.lemma.clone(), status);
            }
            if item.button(cx, ids!(vocab_remove)).clicked(actions) {
                controls
                    .label(cx, ids!(vocab_status_hint))
                    .set_text(cx, localized("正在移除生词…", "Removing word…"));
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
                    vocab_filter_learning,
                    vocab_filter_mastered
                ),
            )
            .selected(cx, actions)
        {
            self.set_vocab_filter(cx, VocabFilter::from_index(index));
        }
        if controls
            .button(cx, ids!(vocab_start_review))
            .clicked(actions)
        {
            let queue = self
                .vocab
                .entries
                .iter()
                .filter(|entry| entry.status == "learning")
                .map(|entry| entry.lemma.clone())
                .collect();
            self.start_vocab_review(cx, queue);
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
            self.submit_vocab_review(cx, "learning");
        }
        if controls
            .button(cx, ids!(vocab_review_known))
            .clicked(actions)
        {
            self.submit_vocab_review(cx, "mastered");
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
            .button(cx, ids!(vocab_review_close))
            .clicked(actions)
        {
            self.finish_vocab_review(cx, localized("已结束本轮复习", "Review ended"));
        }
    }
}
