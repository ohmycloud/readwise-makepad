//! BookShelf custom widget (list & grid shelf projection) and card DSL templates.

use crate::app::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.BookShelfCard = RoundedView{
        width: Fill height: Fit
        new_batch: true
        // Child buttons and top-level overlays must win hit testing. Enabling
        // overload here makes the card deliberately click through both.
        capture_overload: false
        cursor: MouseCursor.Hand
        flow: Right spacing: 14 padding: 12
        align: Align{ y: 0.5 }
        // Let the current reading surface show through, including after a
        // palette change or PortalList item reuse. Cards are not popup panels.
        draw_bg.color: theme.color_u_hidden
        draw_bg.border_radius: 8.0
        cover := View{
            // Use a real initial size; a zero-sized overlay with Fill children
            // can consume the row during cold-start measurement.
            width: 72 height: 92
            flow: Overlay
            cover_ph := SolidView{
                width: Fill height: Fill
                visible: false
                align: Align{ x: 0.5 y: 0.5 }
                draw_bg.color: theme.color_highlight
                draw_bg.border_radius: 4.0
                cover_letter := Label{
                    text: ""
                    draw_text.text_style.font_size: 20
                }
            }
            cover_img := Image{
                width: Fill height: Fill
                fit: ImageFit.Biggest
            }
        }
        info := View{
            width: Fill height: Fit
            flow: Down spacing: 4
            card_title := Label{
                width: Fill
                max_lines: 2
                text_overflow: Ellipsis
                text: ""
                draw_text.text_style.font_size: 14
            }
            card_author := Label{
                width: Fill
                text: ""
                draw_text.color: theme.color_label_inner_inactive
            }
            card_status := Label{
                width: Fill
                text: ""
                draw_text.color: theme.color_highlight
                draw_text.text_style.font_size: 9
            }
        }
        more_btn := ButtonFlatter{
            width: 44 height: 40 text: "•••"
            enable_long_press: true
            draw_text.text_style.font_size: 13
        }
    }

    mod.widgets.BookShelfGridCard = RoundedView{
        width: Fill height: Fit
        new_batch: true
        capture_overload: false
        cursor: MouseCursor.Hand
        flow: Down spacing: 6 padding: 10
        draw_bg.color: theme.color_u_hidden
        draw_bg.border_radius: 10.0
        cover := View{
            width: Fill height: 116
            flow: Overlay
            align: Center
            cover_ph := SolidView{
                width: Fill height: Fill
                visible: false
                new_batch: true
                align: Center
                draw_bg.color: theme.color_highlight
                draw_bg.border_radius: 6.0
                cover_letter := Label{
                    text: ""
                    draw_text.text_style: theme.font_bold{font_size: 28}
                }
            }
            cover_img := Image{
                width: Fill height: Fill
                fit: ImageFit.Smallest
            }
        }
        card_title := Label{
            width: Fill height: 42
            align: Align{x: 0.0 y: 0.0}
            max_lines: 2
            text_overflow: Ellipsis
            text: ""
            draw_text.text_style.font_size: 12
        }
        grid_status_row := View{
            width: Fill
            height: Fit
            flow: Right spacing: 4
            align: Align{y: 0.5}
            card_status := Label{
                width: Fill
                max_lines: 1
                text_overflow: Ellipsis
                text: ""
                draw_text.color: theme.color_highlight
                draw_text.text_style.font_size: 9.5
            }
            more_btn := ButtonFlatter{
                width: 38 height: 34 text: "•••"
                enable_long_press: true
                draw_text.text_style.font_size: 11
            }
        }
    }

    mod.widgets.BookShelfBase = #(BookShelf::register_widget(vm))
    mod.widgets.BookShelf = set_type_default() do mod.widgets.BookShelfBase{
        width: Fill height: Fill
        list := ShelfList{
            width: Fill height: Fill
            padding: Inset{ left: 24 right: 24 top: 8 bottom: 24 }
            spacing: 10
            scroll_bar: ScrollBar{}
            Card := mod.widgets.BookShelfCard{}
            CardAlternate := mod.widgets.BookShelfCard{}
            GridRow := View{
                width: Fill height: Fit
                flow: Right spacing: 8
                grid_cell_0 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_1 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_2 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_3 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_4 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_5 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
            }
            GridRowAlternate := View{
                width: Fill height: Fit
                flow: Right spacing: 8
                grid_cell_0 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_1 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_2 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_3 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_4 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
                grid_cell_5 := View{
                    width: Fill height: Fit
                    grid_card := mod.widgets.BookShelfGridCard{}
                }
            }
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct BookShelf {
    #[deref]
    pub view: View,
    #[rust]
    pub activation_tap: ListTap,
    /// 卡片 WidgetUid → 已加载的封面路径。纹理属于组件实例，不能只按
    /// book_index 缓存：窗口重排可能用一个新卡片实例展示同一本书。
    #[rust]
    pub loaded_covers: HashMap<WidgetUid, Option<String>>,
    #[rust]
    pub cover_revision: usize,
    #[rust]
    pub projection_revision: usize,
    #[rust]
    pub alternate_template: bool,
    #[rust]
    pub last_view_mode: LibraryViewMode,
    #[rust]
    pub grid_columns: usize,
    #[rust]
    pub grid_cover_height: f64,
    #[rust]
    pub list_cover_heights: HashMap<String, f64>,
    #[rust]
    pub list_cover_default_height: Option<f64>,
    #[rust]
    pub list_cover_width: f64,
    #[rust]
    pub last_language: AppLanguage,
}

impl BookShelf {
    pub fn bind_book_card(
        &mut self,
        cx: &mut Cx2d,
        card: &WidgetRef,
        book: &ShelfItem,
        language: AppLanguage,
        show_details: bool,
    ) {
        let letter = book
            .title
            .chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_default();
        let cover_letter = card.label(cx, ids!(cover_letter));
        if cover_letter.text() != letter {
            cover_letter.set_text(cx, &letter);
        }
        let title = card.label(cx, ids!(card_title));
        if title.text() != book.title {
            title.set_text(cx, &book.title);
        }
        if show_details {
            let author = card.label(cx, ids!(card_author));
            if author.text() != book.author {
                author.set_text(cx, &book.author);
            }
        }
        let status = shelf_status(
            language,
            &book.status,
            book.progress_current,
            book.progress_total,
        );
        let card_status = card.label(cx, ids!(card_status));
        if card_status.text() != status {
            card_status.set_text(cx, &status);
        }
        let card_uid = card.widget_uid();
        if shelf_cover_needs_load(&self.loaded_covers, card_uid, &book.cover_path) {
            let img = card.image(cx, ids!(cover_img));
            let cover_placeholder = card.widget(cx, ids!(cover_ph));
            match &book.cover_path {
                Some(path) => {
                    // A cover that is still loading should not flash the
                    // fallback letter or its colored background.
                    cover_placeholder.set_visible(cx, false);
                    // PortalList can reuse this card for a different book.
                    img.set_texture(cx, None);
                    let path = std::path::Path::new(path);
                    if let Err(error) = img.load_image_file_by_path_async(cx, path) {
                        ::log::warn!("封面加载失败 {}: {:?}", path.display(), error);
                        img.set_texture(cx, None);
                        cover_placeholder.set_visible(cx, true);
                    }
                }
                None => {
                    img.set_texture(cx, None);
                    cover_placeholder.set_visible(cx, true);
                }
            }
            if card_uid != WidgetUid(0) {
                self.loaded_covers.insert(card_uid, book.cover_path.clone());
            }
        }
    }

    pub fn grid_columns(&self) -> usize {
        self.grid_columns.max(2)
    }
}

impl Widget for BookShelf {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let shelf = SHELF_VISIBLE.read().unwrap();
        let language = *APP_LANGUAGE.read().unwrap();
        let view_mode = *LIBRARY_VIEW_MODE.read().unwrap();
        let measured_width = self.view.area().rect(cx).size.x;
        let available_width = if measured_width > 0.0 {
            measured_width
        } else {
            cx.display_context.screen_size.x
        };
        let grid_columns = shelf_grid_columns_for_width(available_width);
        let grid_cover_height = shelf_grid_cover_height(available_width, grid_columns);
        let grid_geometry_changed = self.grid_columns != grid_columns
            || (self.grid_cover_height - grid_cover_height).abs() > 0.5;
        let language_changed = self.last_language != language;
        let cover_revision = SHELF_COVER_REVISION.load(Ordering::Relaxed);
        let covers_changed = self.cover_revision != cover_revision;
        self.last_language = language;
        if language_changed {
            // Existing cards have their own cached draw lists. Rebinding their
            // labels during this draw needs a subsequent pass to paint them.
            cx.cx.redraw_all();
        }
        if view_mode == LibraryViewMode::List
            && measured_width > 0.0
            && (self.list_cover_width - measured_width).abs() > 0.5
        {
            self.list_cover_heights.clear();
            self.list_cover_default_height = None;
            self.list_cover_width = measured_width;
        }
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_shelf_list().borrow_mut() {
                if covers_changed {
                    self.loaded_covers.clear();
                }
                self.cover_revision = cover_revision;
                let item_count = if view_mode == LibraryViewMode::Grid {
                    shelf_grid_row_count(shelf.entries.len(), grid_columns)
                } else {
                    shelf.entries.len()
                };
                list.set_item_range(cx, 0, item_count);
                if self.projection_revision != shelf.revision
                    || self.last_view_mode != view_mode
                    || (view_mode == LibraryViewMode::Grid && self.grid_columns != grid_columns)
                {
                    list.set_first_id_and_scroll(0, 0.0);
                    self.projection_revision = shelf.revision;
                    self.last_view_mode = view_mode;
                    self.grid_columns = grid_columns;
                    self.alternate_template = !self.alternate_template;
                }
                self.grid_cover_height = grid_cover_height;
                let template = if view_mode == LibraryViewMode::Grid {
                    if self.alternate_template {
                        id!(GridRowAlternate)
                    } else {
                        id!(GridRow)
                    }
                } else if self.alternate_template {
                    id!(CardAlternate)
                } else {
                    id!(Card)
                };
                while let Some(item_id) = list.next_visible_item(cx) {
                    // PortalList deliberately probes beyond range_end until a pass
                    // draws nothing. Never instantiate that sentinel: doing so gives
                    // it the template's height and turns stale filtered rows into
                    // visible empty cards.
                    if item_id >= item_count {
                        continue;
                    }
                    let (item, existed) = list.item_with_existed(cx, item_id, template);
                    if view_mode == LibraryViewMode::Grid {
                        // Stable rows already have their cell visibility, cover
                        // geometry and labels. Avoid walking six nested card
                        // trees for every scroll frame.
                        if !existed || language_changed || grid_geometry_changed || covers_changed {
                            for (column, cell_id) in [
                                id!(grid_cell_0),
                                id!(grid_cell_1),
                                id!(grid_cell_2),
                                id!(grid_cell_3),
                                id!(grid_cell_4),
                                id!(grid_cell_5),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let cell = item.widget(cx, &[cell_id]);
                                cell.set_visible(cx, column < grid_columns);
                                if column >= grid_columns {
                                    continue;
                                }
                                let card = cell.widget(cx, ids!(grid_card));
                                let book_index = shelf_grid_book_index(
                                    item_id,
                                    column,
                                    grid_columns,
                                    shelf.entries.len(),
                                );
                                card.set_visible(cx, book_index.is_some());
                                if let Some(book_index) = book_index {
                                    if let Some(mut cover) = card.view(cx, ids!(cover)).borrow_mut()
                                    {
                                        let cover_height_matches = matches!(
                                            cover.walk.height,
                                            Size::Fixed(height)
                                                if (height - grid_cover_height).abs() <= 0.5
                                        );
                                        if !cover_height_matches {
                                            cover.walk.height = Size::Fixed(grid_cover_height);
                                        }
                                    }
                                    if !existed || language_changed || covers_changed {
                                        self.bind_book_card(
                                            cx,
                                            &card,
                                            &shelf.entries[book_index],
                                            language,
                                            false,
                                        );
                                    }
                                }
                            }
                        }
                    } else if let Some(book) = shelf.entry_for_item_id(item_id) {
                        if !existed {
                            if let Some(height) = self
                                .list_cover_heights
                                .get(&book.id)
                                .copied()
                                .or(self.list_cover_default_height)
                            {
                                if let Some(mut cover) = item.view(cx, ids!(cover)).borrow_mut() {
                                    let size = shelf_list_cover_size(height, available_width);
                                    cover.walk.width = Size::Fixed(size.x);
                                    cover.walk.height = Size::Fixed(size.y);
                                }
                            }
                        }
                        if !existed || language_changed || covers_changed {
                            self.bind_book_card(cx, &item, book, language, true);
                        }
                    }
                    // ShelfList aligns upward-probed rows after drawing. A
                    // cached card can match its old temporary walk while its
                    // final position has changed, leaving images/text behind.
                    // Rebuild only these visible rows, including nested batches;
                    // image textures and offscreen virtualization stay cached.
                    cx.with_force_redraw(|cx| item.draw_all_unscoped(cx));
                    if view_mode == LibraryViewMode::List {
                        // The info area is current only after drawing. Cached
                        // heights let reused cards render their cover in this
                        // pass; only an actual height change needs another.
                        let info_height = item.view(cx, ids!(info)).area().rect(cx).size.y;
                        if info_height.is_finite() && info_height > 0.0 {
                            if let Some(book) = shelf.entry_for_item_id(item_id) {
                                if self
                                    .list_cover_heights
                                    .get(&book.id)
                                    .is_none_or(|height| (height - info_height).abs() > 0.5)
                                {
                                    self.list_cover_heights.insert(book.id.clone(), info_height);
                                }
                            }
                            self.list_cover_default_height = Some(
                                self.list_cover_default_height
                                    .map_or(info_height, |height| height.min(info_height)),
                            );
                            let cover_size = shelf_list_cover_size(info_height, available_width);
                            let cover_width = cover_size.x;
                            let cover_ref = item.view(cx, ids!(cover));
                            let mut cover_size_changed = false;
                            if let Some(mut cover) = cover_ref.borrow_mut() {
                                let old_width = match cover.walk.width {
                                    Size::Fixed(width) => width,
                                    _ => -1.0,
                                };
                                let old_height = match cover.walk.height {
                                    Size::Fixed(height) => height,
                                    _ => -1.0,
                                };
                                if (old_width - cover_width).abs() > 0.5
                                    || (old_height - cover_size.y).abs() > 0.5
                                {
                                    cover.walk.width = Size::Fixed(cover_width);
                                    cover.walk.height = Size::Fixed(cover_size.y);
                                    cover_size_changed = true;
                                }
                            };
                            if cover_size_changed {
                                // redraw() is ignored during a draw event. Queue this
                                // cached PortalList item for the next frame instead.
                                cx.cx.redraw_area_in_draw(item.area());
                            }
                        }
                    }
                }
            }
        }

        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        let list = self.view.shelf_list(cx, ids!(list));
        let rect = current_clipped_rect(cx, list.area());
        let mut allow_activation = self.activation_tap.allows_click(event, rect);
        // The list still receives every release so it can clear finger capture.
        let mut actions = cx.capture_actions(|cx| self.view.handle_event(cx, event, scope));
        if list.scrolled(&actions) || list.was_scrolling() {
            self.activation_tap.cancel();
            allow_activation = false;
        }
        if !allow_activation {
            actions.retain(|action| {
                !action.as_widget_action().is_some_and(|action| {
                    matches!(action.cast(), ViewAction::FingerUp(_))
                        || matches!(action.cast(), ButtonAction::Clicked(_))
                })
            });
        }
        cx.extend_actions(actions);
    }
}
