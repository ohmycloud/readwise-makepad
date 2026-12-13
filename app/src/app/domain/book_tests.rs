//! Unit tests for `OpenBook`, lazy glossing, links, and reader block classification.

use super::*;

#[cfg(test)]
mod table_block_tests {
    use super::{
        choose_reader_hit_index, disjoint_highlight_paint, is_table_block,
        normalize_math_selection_rects, normalize_rich_selection_rects, ordered_selection_range,
        reader_block_visual_height, reader_drag_moves_forward, reader_fallback_source_index,
        reader_geometry_capture_policy, reader_geometry_width_is_stable,
        reader_markup_available_width, reader_pagination_rows, reader_painted_page_cuts,
        reader_plain_paragraph, reader_rect_in_page_clip, selection_range_in_block,
        supports_unified_reader_hit_test, visual_selection_row_bounds,
    };
    use makepad_widgets::{dvec2, Rect, Vec4f};

    #[test]
    fn displaced_owner_receives_only_one_alpha_layer_for_the_same_colour() {
        let color = Vec4f::from_u32(0xf2c43859);
        let rect = |x| Rect {
            pos: dvec2(x, 0.),
            size: dvec2(20., 10.),
        };
        let paint = disjoint_highlight_paint(vec![
            (color, rect(0.)),
            (color, rect(10.)),
            (color, rect(0.)),
        ]);
        assert_eq!(
            paint.iter().map(|(_, r)| r.size.x * r.size.y).sum::<f64>(),
            300.
        );
        let mixed = disjoint_highlight_paint(vec![
            (color, rect(0.)),
            (Vec4f::from_u32(0x6aa8f059), rect(0.)),
        ]);
        assert_eq!(
            mixed.len(),
            2,
            "different colours keep their existing stacking contract"
        );
    }

    #[test]
    fn displaced_math_keeps_unselected_horizontal_gaps_inside_continuous_row_bands() {
        let rects = [
            Rect {
                pos: dvec2(0., 10.),
                size: dvec2(25., 30.),
            },
            Rect {
                pos: dvec2(100., 10.),
                size: dvec2(20., 30.),
            },
            Rect {
                pos: dvec2(0., 50.),
                size: dvec2(60., 20.),
            },
        ];
        let painted = normalize_math_selection_rects(&rects);
        assert_eq!(painted.len(), 3);
        assert_eq!(painted[0].pos.y, painted[1].pos.y);
        assert_eq!(painted[0].size.y, painted[1].size.y);
        assert_eq!(painted[0].pos.x + painted[0].size.x, 25.);
        assert_eq!(painted[1].pos.x, 100.);
        assert_eq!(painted[0].pos.y + painted[0].size.y, painted[2].pos.y);
    }

    #[test]
    fn recognizes_only_top_level_table_blocks() {
        assert!(is_table_block("  <TABLE class='data'><tr></tr></TABLE>"));
        assert!(!is_table_block("<p>Table 1</p><table></table>"));
        assert!(!is_table_block("<tableau>not a table</tableau>"));
    }

    #[test]
    fn continuous_reader_blocks_use_stable_unified_hit_testing() {
        assert!(supports_unified_reader_hit_test(
            "<p>before <MARK>selected</MARK> after</p>"
        ));
        assert!(supports_unified_reader_hit_test(
            "<p>before <em>italic</em> after</p>"
        ));
        assert!(supports_unified_reader_hit_test(
            "<p>before <ruby t='word'>vocabulary</ruby> after</p>"
        ));
        assert!(supports_unified_reader_hit_test(
            "<p>before <a href='chapter.xhtml'>link</a> after</p>"
        ));
        assert!(supports_unified_reader_hit_test("<p>ordinary text</p>"));
        assert!(supports_unified_reader_hit_test("plain text"));
        assert!(supports_unified_reader_hit_test(
            "<strong>standalone text</strong>"
        ));
        assert!(!supports_unified_reader_hit_test(
            "<p>before <image>name</image> after</p>"
        ));
        assert!(!supports_unified_reader_hit_test(
            "<p><em>caption</em><img src='figure.png'/></p>"
        ));
        assert!(!supports_unified_reader_hit_test(
            "<blockquote><p>quoted</p></blockquote>"
        ));
        assert!(!supports_unified_reader_hit_test("<ul><li>item</li></ul>"));
        assert!(!supports_unified_reader_hit_test(
            "<table><tr><td>cell</td></tr></table>"
        ));
    }

    #[test]
    fn long_plain_paragraph_uses_painted_row_selection_geometry() {
        let text = "夏帆觉得母亲内里已全然换了个人。".repeat(30);
        assert!(reader_plain_paragraph(&format!("<p>{text}</p>")));
        assert!(reader_plain_paragraph(
            "<p class='body'>穿得稍微像样些嘛。</p>"
        ));
        assert!(!reader_plain_paragraph(
            "<p>带有<ruby>注音</ruby>的正文</p>"
        ));
        assert!(!reader_plain_paragraph("<p>带有<em>斜体</em>的正文</p>"));
    }

    #[test]
    fn cross_block_selection_projects_to_visible_text_coordinates() {
        let range = ((2, 4), (4, 7));
        assert_eq!(selection_range_in_block(range, 1, 20), None);
        assert_eq!(selection_range_in_block(range, 2, 20), Some((4, 20)));
        assert_eq!(selection_range_in_block(range, 3, 12), Some((0, 12)));
        assert_eq!(selection_range_in_block(range, 4, 20), Some((0, 7)));
        assert_eq!(selection_range_in_block(range, 5, 20), None);
    }

    #[test]
    fn release_cursor_replaces_a_stale_last_move_across_blocks() {
        let anchor = (2, 4);
        let stale_move = (2, 18);
        let release = (4, 7);
        assert_eq!(
            ordered_selection_range(anchor, stale_move),
            (anchor, stale_move)
        );

        let final_range = ordered_selection_range(anchor, release);
        assert_eq!(final_range, (anchor, release));
        assert_eq!(selection_range_in_block(final_range, 2, 20), Some((4, 20)));
        assert_eq!(selection_range_in_block(final_range, 3, 12), Some((0, 12)));
        assert_eq!(selection_range_in_block(final_range, 4, 20), Some((0, 7)));
    }

    #[test]
    fn real_rich_text_hit_owns_visual_line_changes() {
        // The continuous fallback still thinks the pointer is on the preceding
        // visual line. A progressing native hit must win.
        assert_eq!(choose_reader_hit_index(42, 31, 30, true, true), 42);
    }

    #[test]
    fn continuous_fallback_only_bridges_a_stuck_inline_run() {
        assert_eq!(choose_reader_hit_index(30, 36, 30, true, true), 36);
        assert_eq!(choose_reader_hit_index(30, 36, 30, true, false), 30);
        assert_eq!(choose_reader_hit_index(30, 24, 30, false, true), 24);
    }

    #[test]
    fn drag_direction_follows_the_last_pointer_sample_so_selection_can_shrink() {
        assert!(reader_drag_moves_forward(
            dvec2(120.0, 40.0),
            dvec2(126.0, 43.0)
        ));
        assert!(!reader_drag_moves_forward(
            dvec2(126.0, 40.0),
            dvec2(120.0, 43.0)
        ));
        assert!(!reader_drag_moves_forward(
            dvec2(120.0, 60.0),
            dvec2(200.0, 40.0)
        ));
        assert_eq!(choose_reader_hit_index(34, 34, 36, false, true), 34);
    }

    #[test]
    fn rich_selection_merges_and_bottom_aligns_a_raised_ruby_fragment() {
        let rects = normalize_rich_selection_rects(&[
            Rect {
                pos: dvec2(10.0, 20.0),
                size: dvec2(30.0, 14.0),
            },
            Rect {
                pos: dvec2(40.0, 12.0),
                size: dvec2(20.0, 14.0),
            },
            Rect {
                pos: dvec2(60.0, 20.0),
                size: dvec2(35.0, 14.0),
            },
        ]);
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].pos, dvec2(10.0, 18.0));
        assert_eq!(rects[0].size, dvec2(85.0, 18.0));
    }

    #[test]
    fn rich_selection_joins_the_vertical_gap_between_actual_wrapped_rows() {
        let rects = normalize_rich_selection_rects(&[
            Rect {
                pos: dvec2(50.0, 20.0),
                size: dvec2(50.0, 14.0),
            },
            Rect {
                pos: dvec2(10.0, 40.0),
                size: dvec2(70.0, 14.0),
            },
        ]);
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0].pos.y + rects[0].size.y, rects[1].pos.y);
    }

    #[test]
    fn rich_selection_rows_share_one_boundary_even_when_tall_annotations_overlap() {
        let rects = normalize_rich_selection_rects(&[
            Rect {
                pos: dvec2(20.0, 20.0),
                size: dvec2(80.0, 20.0),
            },
            Rect {
                pos: dvec2(10.0, 34.0),
                size: dvec2(90.0, 20.0),
            },
        ]);
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0].pos.y + rects[0].size.y, rects[1].pos.y);
        assert!(rects[0].pos.y + rects[0].size.y <= 37.0);
    }

    #[test]
    fn paged_highlight_clip_prevents_last_line_and_first_line_slivers_bleeding_across_pages() {
        // Paragraph split at y=120: previous page shows y=0..120, next page shows y=120..400.
        let prev_clip = Rect {
            pos: dvec2(40.0, 0.0),
            size: dvec2(400.0, 120.0),
        };
        let next_clip = Rect {
            pos: dvec2(40.0, 120.0),
            size: dvec2(400.0, 280.0),
        };
        // Highlighted last line on previous page extends 4px past cut_y (100..124).
        let last_line_hl = Rect {
            pos: dvec2(40.0, 100.0),
            size: dvec2(320.0, 24.0),
        };
        assert_eq!(
            reader_rect_in_page_clip(last_line_hl, prev_clip),
            Some(Rect {
                pos: dvec2(40.0, 100.0),
                size: dvec2(320.0, 20.0),
            })
        );
        // Must NOT bleed a 4px sliver onto the top of the next page.
        assert_eq!(reader_rect_in_page_clip(last_line_hl, next_clip), None);

        // Highlighted first line on next page extends 3px above cut_y (117..141).
        let first_line_hl = Rect {
            pos: dvec2(40.0, 117.0),
            size: dvec2(260.0, 24.0),
        };
        // Must NOT bleed a 3px sliver onto the bottom of the previous page.
        assert_eq!(reader_rect_in_page_clip(first_line_hl, prev_clip), None);
        assert_eq!(
            reader_rect_in_page_clip(first_line_hl, next_clip),
            Some(Rect {
                pos: dvec2(40.0, 120.0),
                size: dvec2(260.0, 21.0),
            })
        );
    }

    #[test]
    fn page_cuts_use_raw_row_gaps_instead_of_selection_strip_boundaries() {
        let rects = [
            Rect {
                pos: dvec2(20.0, 20.0),
                size: dvec2(80.0, 20.0),
            },
            Rect {
                pos: dvec2(10.0, 34.0),
                size: dvec2(90.0, 20.0),
            },
            Rect {
                pos: dvec2(10.0, 68.0),
                size: dvec2(90.0, 20.0),
            },
        ];
        // The first two visual rows overlap, so a cut at the selection
        // strip's midpoint would remove part of a letter on either page.
        let cuts = reader_pagination_rows(&rects);
        assert_eq!(cuts.len(), 1);
        assert_eq!(cuts[0].0, 54.0);
        assert_eq!(cuts[0].1, dvec2(10.5, 78.0));
    }

    #[test]
    fn padded_selection_rows_still_produce_a_complete_line_page_cut() {
        use crate::reader_columns::{compose_page, BlockMetrics, LineBoundary, PageAnchor};

        let rects = [
            Rect {
                pos: dvec2(10.0, 10.0),
                size: dvec2(90.0, 20.0),
            },
            Rect {
                pos: dvec2(10.0, 26.0),
                size: dvec2(90.0, 20.0),
            },
        ];
        let cuts = reader_pagination_rows(&rects);
        assert_eq!(cuts.len(), 1);
        assert_eq!(cuts[0].0, 28.0);
        let metrics = [Some(BlockMetrics {
            height: 50.0,
            boundaries: vec![LineBoundary {
                y: cuts[0].0,
                source: 10,
            }],
            keep_together: false,
        })];
        let first = compose_page(&metrics, PageAnchor::default(), 30.0).unwrap();
        assert_eq!(first.next.y, 28.0);
        let second = compose_page(&metrics, first.next, 30.0).unwrap();
        assert_eq!(second.fragments[0].from, 28.0);
        assert_eq!(second.fragments[0].to, 50.0);
    }

    #[test]
    fn missing_text_map_keeps_monotone_line_sources() {
        assert_eq!(reader_fallback_source_index(0, 100, 80), 0);
        assert_eq!(reader_fallback_source_index(50, 100, 80), 40);
        assert_eq!(reader_fallback_source_index(100, 100, 80), 80);
    }

    #[test]
    fn painted_page_cuts_follow_shifted_glyph_rows() {
        let rows = [
            (
                Rect {
                    pos: dvec2(10.0, 20.0),
                    size: dvec2(40.0, 12.0),
                },
                0,
            ),
            (
                Rect {
                    pos: dvec2(50.0, 20.0),
                    size: dvec2(40.0, 12.0),
                },
                4,
            ),
            (
                Rect {
                    pos: dvec2(10.0, 46.0),
                    size: dvec2(80.0, 12.0),
                },
                10,
            ),
        ];
        assert_eq!(reader_painted_page_cuts(&rows), vec![(34.0, 10)]);
    }

    #[test]
    fn last_row_moves_whole_when_ink_reaches_the_page_edge() {
        use crate::reader_columns::{compose_page, BlockMetrics, LineBoundary, PageAnchor};

        // Measured from the two last painted lines of 夏帆 191/192. The
        // layout row box had suggested 156.3, which bisected the last ink.
        let rows = [
            (
                Rect {
                    pos: dvec2(4.3, 127.1767),
                    size: dvec2(478.6, 13.7067),
                },
                541,
            ),
            (
                Rect {
                    pos: dvec2(3.09, 151.1533),
                    size: dvec2(391.76, 13.4667),
                },
                649,
            ),
        ];
        let cut = reader_painted_page_cuts(&rows)[0].0;
        assert!(cut > 140.8834 && cut < 151.1533);
        let metrics = [Some(BlockMetrics {
            height: 181.7,
            boundaries: vec![LineBoundary {
                y: cut,
                source: 649,
            }],
            keep_together: false,
        })];
        let first = compose_page(&metrics, PageAnchor::default(), 166.65).unwrap();
        assert_eq!(first.next.y, cut);
    }

    #[test]
    fn page_cut_never_crosses_a_later_run_on_an_earlier_visual_row() {
        // TextFlow draws a wrapping run before the next inline run. The
        // latter can extend below an apparent gap between the first run's
        // rows, even though it is still part of the upper visual row.
        let rows = [
            (
                Rect {
                    pos: dvec2(10.0, 20.0),
                    size: dvec2(40.0, 12.0),
                },
                0,
            ),
            (
                Rect {
                    pos: dvec2(10.0, 46.0),
                    size: dvec2(80.0, 12.0),
                },
                10,
            ),
            (
                Rect {
                    pos: dvec2(50.0, 20.0),
                    size: dvec2(40.0, 30.0),
                },
                4,
            ),
            (
                Rect {
                    pos: dvec2(10.0, 72.0),
                    size: dvec2(80.0, 12.0),
                },
                20,
            ),
        ];
        assert_eq!(reader_painted_page_cuts(&rows), vec![(60.0, 20)]);
    }

    #[test]
    fn paragraph_height_includes_the_last_painted_row() {
        assert_eq!(reader_block_visual_height(124.7, 127.9), 128.9);
        assert_eq!(reader_block_visual_height(124.7, 120.0), 124.7);
    }

    #[test]
    fn resized_portal_item_must_stabilize_before_geometry_is_cached() {
        assert!(!reader_geometry_width_is_stable(720.0, 540.0));
        assert!(!reader_geometry_width_is_stable(0.0, 540.0));
        assert!(reader_geometry_width_is_stable(540.0, 540.25));
    }

    #[test]
    fn live_drag_paints_immediately_while_persistent_cache_waits() {
        let current = Some((12, 38));
        assert_eq!(
            reader_geometry_capture_policy(current, current, false),
            (true, false)
        );
        assert_eq!(
            reader_geometry_capture_policy(current, current, true),
            (true, true)
        );
    }

    #[test]
    fn adjacent_selected_rows_share_the_gap_boundary() {
        let first = visual_selection_row_bounds(None, 0.0, 10.0, Some(20.0), 2.0);
        let second = visual_selection_row_bounds(Some(10.0), 20.0, 30.0, None, 2.0);
        assert_eq!(first, (-2.0, 15.0));
        assert_eq!(second, (15.0, 32.0));
        assert_eq!(first.1, second.0);
    }

    #[test]
    fn reader_overlay_uses_fill_host_when_html_area_is_content_sized() {
        let host = Rect {
            pos: dvec2(40.0, 20.0),
            size: dvec2(720.0, 120.0),
        };
        let stale_content_area = Rect {
            pos: dvec2(40.0, 20.0),
            size: dvec2(318.0, 120.0),
        };
        assert_eq!(
            reader_markup_available_width(host, stale_content_area, 0.0, 0.0),
            720.0
        );
    }

    #[test]
    fn reader_overlay_keeps_html_width_when_it_extends_past_host() {
        let host = Rect {
            pos: dvec2(40.0, 20.0),
            size: dvec2(640.0, 120.0),
        };
        let html = Rect {
            pos: dvec2(48.0, 20.0),
            size: dvec2(660.0, 120.0),
        };
        assert_eq!(reader_markup_available_width(host, html, 8.0, 8.0), 644.0);
    }
}

#[cfg(test)]
mod lazy_gloss_tests {
    use super::*;

    fn book() -> OpenBook {
        OpenBook {
            id: "book".to_string(),
            source_key: None,
            math: Default::default(),
            title: "Book".to_string(),
            chapters: vec![
                "<p>The solitude.</p>".to_string(),
                "<p>A murmur.</p>".to_string(),
            ],
            chapter_paths: vec!["Text/one.xhtml".into(), "Text/two.xhtml".into()],
            figure_targets: vec![HashMap::new(), HashMap::new()],
            glossed_chapter_chunks: vec![None, None],
            glosses: HashMap::from([
                ("solitude".to_string(), "孤独".to_string()),
                ("murmur".to_string(), "低语".to_string()),
            ]),
            lexicon: Default::default(),
            english_level: EnglishLevel::A1,
            domain: None,
            known_words: HashSet::new(),
            toc: Vec::new(),
            highlights: HashMap::new(),
        }
    }

    #[test]
    fn pdf_text_uses_epub_ruby_highlight_and_stable_pagination_coordinates() {
        let directory =
            std::env::temp_dir().join(format!("readwise-pdf-reader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("book.pdf");
        std::fs::write(
            &path,
            include_bytes!("../../../../core/tests/fixtures/reader-text.pdf"),
        )
        .unwrap();
        let loaded = readwise_core::books::load_imported_chapters_with_toc(&path).unwrap();
        let mut book = book();
        book.chapters = loaded
            .chapters
            .iter()
            .map(|chapter| chapter.html.clone())
            .collect();
        book.chapter_paths = loaded
            .chapters
            .iter()
            .map(|chapter| chapter.source_path.clone())
            .collect();
        book.toc = loaded.toc;
        book.glosses.insert("reader".into(), "读者".into());
        let first = book.chapter_chunks(0, true).unwrap();
        let second = book.chapter_chunks(1, true).unwrap();
        assert!(first.join("").contains("<ruby>solitude"));
        assert!(second.join("").contains("<ruby>reader"));
        let text = readwise_core::vocab::annotate::rendered_text(&first[0]);
        let start = text.find("solitude").unwrap();
        let highlight = readwise_core::books::Highlight {
            id: "pdf-highlight".into(),
            start_block: 0,
            end_block: 0,
            start_char: start,
            end_char: start + "solitude".len(),
            color: "yellow".into(),
        };
        assert_eq!(
            highlight_range_in_block(&highlight, 0, text.len()),
            Some((start, start + 8))
        );
        let signature = reader_page_layout_signature(0, 17, 25);
        book.mark_word_known("solitude");
        book.mark_word_known("reader");
        for (index, before) in [first, second].iter().enumerate() {
            let after = book.chapter_chunks(index, true).unwrap();
            assert_eq!(before.len(), after.len());
            assert_eq!(
                readwise_core::vocab::annotate::rendered_text(&before.join("")),
                readwise_core::vocab::annotate::rendered_text(&after.join(""))
            );
            assert!(!after.join("").contains("孤独"));
            assert!(!after.join("").contains("读者"));
            assert_eq!(
                pagination_chapter_chunks(
                    &book.chapters[index],
                    book.glossed_chapter_chunks[index].clone(),
                    true,
                    &book.glosses,
                    &book.known_words
                ),
                after
            );
        }
        assert_eq!(reader_page_layout_signature(0, 17, 25), signature);
        let reopened = readwise_core::books::load_imported_chapters_with_toc(&path).unwrap();
        assert_eq!(reopened.chapters[0].html, book.chapters[0]);
        // Old image-reader page bookmarks still address the same original page.
        assert_eq!(ReaderLocation::decode("v3:1:0:0", 2).chapter, 1);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn proficiency_switches_rebuild_visited_and_background_chunks_consistently() {
        use readwise_core::vocab::reader_lexicon::ReaderLexicon;
        let mut book = book();
        book.chapters = vec!["<p>forest murmur solitude vigil abjure.</p>".into(); 2];
        book.lexicon = ReaderLexicon::builtin();
        book.lexicon.custom = HashMap::from([("forest".into(), "森林".into())]);
        book.glosses = book.lexicon.select(EnglishLevel::A1);
        let raw = book.chapters.clone();
        let first = book.chapter_chunks(0, true).unwrap();
        let _ = book.chapter_chunks(1, true).unwrap();
        assert!(!book.set_english_level(EnglishLevel::A1));
        assert_eq!(book.glossed_chapter_chunks[0].as_ref(), Some(&first));
        assert!(book.set_english_level(EnglishLevel::B2));
        assert!(book.glossed_chapter_chunks.iter().all(Option::is_none));
        let b2 = book.chapter_chunks(0, true).unwrap();
        assert!(b2.join("").contains("<ruby>vigil"));
        assert!(!b2.join("").contains("<ruby>solitude"));
        for index in 0..2 {
            let prepared = pagination_chapter_chunks(
                &raw[index],
                book.glossed_chapter_chunks[index].clone(),
                true,
                &book.glosses,
                &book.known_words,
            );
            assert_eq!(book.chapter_chunks(index, true).unwrap(), prepared);
        }
        assert!(book.set_english_level(EnglishLevel::C3));
        let custom = book.chapter_chunks(0, true).unwrap();
        assert_eq!(custom.join("").matches("<ruby>").count(), 1);
        assert!(custom.join("").contains("<ruby>forest"));
        book.mark_word_known("forest");
        let silent = book.chapter_chunks(0, true).unwrap();
        assert!(silent.join("").contains(&format!(
            "<ruby>forest{}</ruby>",
            readwise_core::vocab::annotate::RUBY_SEP
        )));
        assert_eq!(
            readwise_core::vocab::annotate::rendered_text(&custom.join("")),
            readwise_core::vocab::annotate::rendered_text(&silent.join(""))
        );
        assert!(!book.set_english_level(EnglishLevel::C3));
        assert_eq!(book.chapter_chunks(0, true).unwrap(), silent);
        assert!(book.set_english_level(EnglishLevel::A1));
        assert!(!book
            .chapter_chunks(1, true)
            .unwrap()
            .join("")
            .contains("<ruby>forest"));
        assert_eq!(book.chapters, raw);
    }

    #[test]
    fn glosses_only_the_requested_chapter_and_keeps_raw_html() {
        let mut book = book();
        let second = book.chapter_chunks(1, true).unwrap().join("");
        assert!(second.contains("<ruby>murmur"));
        assert!(book.glossed_chapter_chunks[0].is_none());
        assert!(book.glossed_chapter_chunks[1].is_some());

        let raw_first = book.chapter_chunks(0, false).unwrap().join("");
        assert_eq!(raw_first, "<p>The solitude.</p>");
        assert!(book.glossed_chapter_chunks[0].is_none());
    }

    #[test]
    fn newly_known_words_are_skipped_by_uncached_chapters() {
        let mut book = book();
        book.mark_word_known("solitude");
        let first = book.chapter_chunks(0, true).unwrap().join("");
        assert!(!first.contains("<ruby>solitude"));
    }

    #[test]
    fn marking_inflected_surface_word_known_silences_current_and_skips_later_chapters() {
        let mut book = book();
        book.chapters = vec![
            "<p>This is page one.</p>".into(),
            "<p>This is page two.</p>".into(),
        ];
        book.glosses
            .insert("is".into(), "be的现在式第三人称".into());
        let first_before = book.chapter_chunks(0, true).unwrap().join("");
        assert!(first_before.contains("<ruby>is\u{e000}be的现在式第三人称</ruby>"));
        assert!(book.glossed_chapter_chunks[1].is_none());

        let lemma = readwise_core::vocab::lemma::lemmatize("is");
        assert_eq!(lemma, "be");
        let sig_before = reader_page_layout_signature(0, 7, 10);
        book.mark_word_known(&lemma);
        assert_eq!(reader_page_layout_signature(0, 7, 10), sig_before);

        // Current (cached) chapter keeps ruby slot in place without gloss text.
        let first_after = book.chapter_chunks(0, true).unwrap().join("");
        assert!(
            first_after.contains("<ruby>is\u{e000}</ruby>"),
            "{first_after}"
        );
        assert!(!first_after.contains("be的现在式第三人称"), "{first_after}");

        // Later (uncached) chapter must not re-annotate "is".
        let second = book.chapter_chunks(1, true).unwrap().join("");
        assert!(!second.contains("<ruby>is"), "{second}");
        assert!(!second.contains("be的现在式第三人称"), "{second}");

        // Background pagination for the later chapter matches identically.
        assert_eq!(
            pagination_chapter_chunks(
                &book.chapters[1],
                book.glossed_chapter_chunks[1].clone(),
                true,
                &book.glosses,
                &book.known_words,
            ),
            book.chapter_chunks(1, true).unwrap()
        );
    }

    #[test]
    fn newly_known_words_are_silenced_without_changing_cached_ruby_slots() {
        let mut book = book();
        let before = book.chapter_chunks(0, true).unwrap();

        book.mark_word_known("solitude");

        let after = book.chapter_chunks(0, true).unwrap();
        assert_eq!(before.len(), after.len());
        assert_eq!(
            readwise_core::vocab::annotate::rendered_text(&before.join("")),
            readwise_core::vocab::annotate::rendered_text(&after.join(""))
        );
        assert!(after.join("").contains("<ruby>solitude\u{e000}</ruby>"));
        assert!(!after.join("").contains("孤独"));
        assert_eq!(
            pagination_chapter_chunks(
                &book.chapters[0],
                book.glossed_chapter_chunks[0].clone(),
                true,
                &book.glosses,
                &book.known_words,
            ),
            after
        );
        // The annotation switch must still project the untouched source HTML.
        assert_eq!(
            pagination_chapter_chunks(
                &book.chapters[0],
                book.glossed_chapter_chunks[0].clone(),
                false,
                &book.glosses,
                &book.known_words,
            ),
            vec![book.chapters[0].clone()]
        );
    }

    #[test]
    fn known_word_recount_does_not_change_visible_layout_signature() {
        let mut book = book();
        let mut paragraphs = book.chapter_chunks(0, true).unwrap();
        let signature = reader_page_layout_signature(0, 7, 10);
        let revision = READER_BOOK_PAGINATION_REVISION.load(Ordering::Relaxed);

        book.mark_word_known("solitude");
        assert!(silence_paragraph_glosses(&mut paragraphs, "solitude"));
        assert_ne!(
            READER_BOOK_PAGINATION_REVISION.load(Ordering::Relaxed),
            revision
        );
        assert_eq!(reader_page_layout_signature(0, 7, 10), signature);
        assert_eq!(paragraphs, book.chapter_chunks(0, true).unwrap());

        // Actual text, chapter, or typography changes must still remeasure.
        assert_ne!(reader_page_layout_signature(0, 8, 10), signature);
        assert_ne!(reader_page_layout_signature(1, 7, 10), signature);
        assert_ne!(reader_page_layout_signature(0, 7, 11), signature);
    }

    #[test]
    fn failed_known_word_save_restores_cached_glosses() {
        let mut book = book();
        assert!(book
            .chapter_chunks(0, true)
            .unwrap()
            .join("")
            .contains("<ruby>solitude"));
        book.mark_word_known("solitude");
        assert!(!book
            .chapter_chunks(0, true)
            .unwrap()
            .join("")
            .contains("孤独"));

        book.unmark_word_known("solitude");
        assert!(book
            .chapter_chunks(0, true)
            .unwrap()
            .join("")
            .contains("<ruby>solitude"));
    }

    #[test]
    fn cached_glossed_chunks_are_reused_without_exposing_mutable_cache_state() {
        let mut book = book();
        let mut first = book.chapter_chunks(0, true).unwrap();
        first[0].clear();

        let second = book.chapter_chunks(0, true).unwrap();
        assert!(second[0].contains("<ruby>solitude"));
        assert!(book.glossed_chapter_chunks[0].is_some());
    }

    #[test]
    fn long_glossed_chapter_reuses_its_portal_block_projection() {
        let mut book = book();
        book.chapters[0] = (0..512)
            .map(|idx| format!("<p>Paragraph {idx}: solitude.</p>"))
            .collect();

        let first = book.chapter_chunks(0, true).unwrap();
        assert_eq!(first.len(), 512);
        book.chapters[0] = "<p>Replacement content.</p>".to_string();

        let second = book.chapter_chunks(0, true).unwrap();
        assert_eq!(second, first);
    }

    #[test]
    fn reader_links_resolve_external_relative_and_fragment_targets() {
        let mut book = book();
        book.figure_targets[0].insert("fig3-1".into(), "/books/res/fig3-1.png".into());
        book.figure_targets[1].insert("fig3-2".into(), "/books/res/fig3-2.png".into());
        assert_eq!(
            resolve_reader_link(&book, 0, "https://example.org/"),
            ReaderLinkTarget::External("https://example.org/".into())
        );
        assert_eq!(
            resolve_reader_link(&book, 0, "two.xhtml#section"),
            ReaderLinkTarget::Chapter {
                index: 1,
                fragment: Some("section".into())
            }
        );
        assert_eq!(
            resolve_reader_link(&book, 1, "#part"),
            ReaderLinkTarget::Chapter {
                index: 1,
                fragment: Some("part".into())
            }
        );
        assert_eq!(
            resolve_reader_link(&book, 0, "#fig3-1"),
            ReaderLinkTarget::Image("/books/res/fig3-1.png".into())
        );
        assert_eq!(
            resolve_reader_link(&book, 0, "two.xhtml#fig3-2"),
            ReaderLinkTarget::Image("/books/res/fig3-2.png".into())
        );
        assert_eq!(
            resolve_reader_link(&book, 0, "javascript:bad()"),
            ReaderLinkTarget::Unsupported
        );
        assert_eq!(
            reader_anchor_block(
                &["<p>x</p>".into(), "<h2 id=\"part\">y</h2>".into()],
                "part"
            ),
            1
        );
    }
}
