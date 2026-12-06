//! The shop example: a grid of thousands of products, a long list of deals, product pages and a
//! cart. Written once in Rust, generated as SwiftUI and Jetpack Compose.
use app_logic::*;
use realnative::prelude::*;

pub mod theme;

#[rn::app]
pub fn app() -> App {
    tabs![
        tab(shop, tr!("Shop")).icon("tab_shop"),
        tab(discover, tr!("Discover")).icon("tab_discover"),
        tab(deals, tr!("Deals")).icon("tab_deals"),
        tab(cart, tr!("Cart")).icon("tab_cart"),
    ]
}

/// The catalog: search, categories, a promo banner and the product grid (built as it scrolls in).
#[rn::screen(logic = Shop)]
pub fn shop(vm: &ShopVm, ui: &Ui<ShopEvent>) -> View {
    ui.title(tr!("Shop"));
    let grid = ui.scroll_ref();
    vstack![
    hstack![
        text(&vm.seen).apply(theme::muted).flex(1.0),
        pressable(text(tr!("Top")).font(theme::CHIP_TEXT).color(theme::PRIMARY))
            .hit_slop(theme::SPACE_S)
            .on_press(grid.scroll_to_index(0, true)),
    ]
    .padding_h(theme::SPACE_L)
    .padding_v(theme::SPACE_XS),
    list(&vm.products, |p| {
        pressable(
            vstack![
                image(&p.image_url).aspect_ratio(1.0).corner_radius(theme::RADIUS).clip(),
                hstack![
                    vstack![
                        text(&p.name).font(theme::NAME).color(theme::INK).max_lines(1),
                        hstack![
                            text(&p.price).font(theme::PRICE).color(theme::INK),
                            show_if(p.has_old_price, text(&p.old_price).apply(theme::old_price)),
                        ]
                        .gap(theme::SPACE_XS)
                        .align(Align::Center),
                        text(&p.rating).font(theme::SMALL).color(theme::STAR),
                    ]
                    .gap(2.0)
                    .flex(1.0),
                    pressable(heart(p.favorite))
                        .hit_slop(theme::SPACE_S)
                        .accessibility_label(&p.favorite_label)
                        .on_press(ui.send(ShopEvent::ToggleFavorite(p.id.clone()))),
                ]
                .gap(theme::SPACE_XS)
                .padding_h(theme::SPACE_XS),
            ]
            .gap(theme::SPACE_S)
            .padding(theme::SPACE_S)
            .apply(theme::card),
        )
        .accessibility_label(&p.name)
        .on_press(ui.push_with(product, &p.id))
    })
    .columns(2)
    .column_gap(theme::SPACE_M)
    .row_gap(theme::SPACE_M)
    .header(
        vstack![
            input(&vm.search)
                .placeholder(tr!("Search products"))
                .on_change(ui.send_with(ShopEvent::Search))
                .return_key(ReturnKey::Search),
            list(&vm.categories, |c| {
                pressable(if c.selected {
                    text(&c.label).font(theme::CHIP_TEXT).color(theme::ON_PRIMARY).padding_h(theme::SPACE_L).padding_v(theme::SPACE_S).background(theme::PRIMARY).corner_radius(theme::PILL)
                } else {
                    text(&c.label).font(theme::CHIP_TEXT).color(theme::INK).padding_h(theme::SPACE_L).padding_v(theme::SPACE_S).background(theme::CHIP).corner_radius(theme::PILL)
                })
                .on_press(ui.send(ShopEvent::Category(c.id.clone())))
            })
            .horizontal()
            .shows_indicators(false)
            .separator(vstack![].width(theme::SPACE_S))
            .height(38.0),
            vstack![
                text(tr!("Winter sale")).font(theme::HERO).color(theme::WHITE),
                text(tr!("Up to 50% off lamps, throws and everything cozy.")).font(theme::BODY).color(theme::WHITE),
            ]
            .gap(theme::SPACE_XS)
            .padding(theme::SPACE_XL)
            .gradient_horizontal(theme::BANNER_FROM, theme::BANNER_TO)
            .corner_radius(theme::RADIUS),
            hstack![text(&vm.count).apply(theme::muted).flex(1.0), text(&vm.cart).apply(theme::muted)],
        ]
        .gap(theme::SPACE_M),
    )
    .on_end_reached(ui.send(ShopEvent::LoadMore))
    .on_viewable_items_changed(ui.send_with(ShopEvent::Seen))
    .scroll_ref(&grid)
    .keyboard_dismiss(KeyboardDismiss::OnDrag)
    .content_padding(theme::SPACE_L)
    .flex(1.0),
    ]
}

/// A catalog browser that can be opened directly on desktop and mobile.
#[rn::screen(logic = Shop)]
pub fn catalog(vm: &ShopVm, ui: &Ui<ShopEvent>) -> View {
    ui.title(tr!("catalog.title"));
    vstack![
        hstack![
            text(tr!("catalog.title")).style(TextStyle::Title).heading().flex(1.0),
            text(&vm.count).style(TextStyle::Caption),
        ].align(Align::Center),
        input(&vm.search)
            .placeholder(tr!("Search products"))
            .accessibility_label(tr!("Search products"))
            .on_change(ui.send_with(ShopEvent::Search)),
        list(&vm.categories, |category| {
            button(&category.label)
                .enabled(!category.selected)
                .on_press(ui.send(ShopEvent::Category(category.id.clone())))
        })
        .horizontal()
        .separator(vstack![].width(theme::SPACE_S))
        .height(48.0),
        list(&vm.products, |product| {
            hstack![
                vstack![
                    text(&product.name).style(TextStyle::Headline),
                    hstack![
                        text(&product.price),
                        if product.has_old_price { text(&product.old_price).style(TextStyle::Caption) } else { empty() },
                        text(&product.rating).style(TextStyle::Caption),
                    ].align(Align::Center).gap(theme::SPACE_S),
                ].gap(theme::SPACE_XS).flex(1.0),
                button(&product.favorite_label)
                    .on_press(ui.send(ShopEvent::ToggleFavorite(product.id.clone()))),
            ]
            .align(Align::Center)
            .gap(theme::SPACE_M)
            .padding(theme::SPACE_M)
        })
        .separator(vstack![].height(1.0).background(theme::CHIP))
        .empty(text(tr!("catalog.empty")).padding(theme::SPACE_M))
        .flex(1.0),
        hstack![
            progress_bar(vm.loaded_fraction)
                .tint(theme::PRIMARY)
                .height(8.0)
                .accessibility_label(tr!("catalog.loaded"))
                .flex(1.0),
            button(tr!("catalog.more"))
                .enabled(vm.can_load_more)
                .on_press(ui.send(ShopEvent::LoadMore)),
        ].align(Align::Center).gap(theme::SPACE_M),
    ].gap(theme::SPACE_M).padding(theme::SPACE_L)
}

/// Shelves of products: a vertical list whose rows are horizontal lists, each built as it scrolls in.
#[rn::screen(logic = Discover)]
pub fn discover(vm: &DiscoverVm, ui: &Ui<DiscoverEvent>) -> View {
    ui.title(tr!("Discover"));
    list(&vm.shelves, |s| {
        vstack![
            text(&s.title).font(theme::TITLE).color(theme::INK).padding_h(theme::SPACE_L),
            list(&s.products, |p| {
                pressable(
                    vstack![
                        image(&p.image_url).width(theme::SHELF).height(theme::SHELF).corner_radius(theme::RADIUS).clip(),
                        hstack![
                            vstack![
                                text(&p.name).font(theme::NAME).color(theme::INK).max_lines(1),
                                text(&p.price).font(theme::PRICE).color(theme::INK),
                            ]
                            .gap(2.0)
                            .flex(1.0),
                            pressable(heart(p.favorite))
                                .hit_slop(theme::SPACE_S)
                                .accessibility_label(&p.favorite_label)
                                .on_press(ui.send(DiscoverEvent::ToggleFavorite(p.id.clone()))),
                        ]
                        .gap(theme::SPACE_XS),
                    ]
                    .gap(theme::SPACE_S)
                    .width(theme::SHELF),
                )
                .accessibility_label(&p.name)
                .on_press(ui.push_with(product, &p.id))
            })
            .horizontal()
            .shows_indicators(false)
            .separator(vstack![].width(theme::SPACE_M))
            .content_padding_h(theme::SPACE_L)
            .height(theme::SHELF_ROW),
        ]
        .gap(theme::SPACE_S)
    })
    .header(
        vstack![
            text(tr!("Quick picks")).font(theme::TITLE).color(theme::INK).padding_h(theme::SPACE_L),
            list(&vm.quick, |p| {
                pressable(
                    hstack![
                        image(&p.image_url).width(theme::QUICK_THUMB).height(theme::QUICK_THUMB).corner_radius(theme::RADIUS_S).clip(),
                        vstack![
                            text(&p.name).font(theme::NAME).color(theme::INK).max_lines(1),
                            text(&p.price).font(theme::PRICE).color(theme::INK),
                        ]
                        .gap(2.0)
                        .flex(1.0),
                    ]
                    .gap(theme::SPACE_S)
                    .align(Align::Center)
                    .width(theme::QUICK_PICK),
                )
                .accessibility_label(&p.name)
                .on_press(ui.push_with(product, &p.id))
            })
            .horizontal()
            .rows(2)
            .row_gap(theme::SPACE_M)
            .column_gap(theme::SPACE_L)
            .shows_indicators(false)
            .content_padding_h(theme::SPACE_L)
            .height(theme::QUICK_GRID),
        ]
        .gap(theme::SPACE_S)
        .padding_v(theme::SPACE_S),
    )
    .separator(vstack![].height(theme::SPACE_XL))
    .maintain_visible_content_position()
    .autoscroll_to_top_threshold(80.0)
    .on_refresh(ui.send(DiscoverEvent::Refresh))
    .refreshing(vm.refreshing)
    .content_padding_v(theme::SPACE_L)
}

/// A favorite mark: filled when the product is a favorite.
#[rn::component]
pub fn heart(on: bool) -> View {
    if on {
        text("♥").font(theme::ICON).color(theme::HEART)
    } else {
        text("♡").font(theme::ICON).color(theme::MUTED)
    }
}

/// A product: photos, price, description, the cart button and similar products.
#[rn::screen(logic = ProductDetail)]
pub fn product(vm: &ProductVm, ui: &Ui<ProductEvent>) -> View {
    ui.title(&vm.category);
    scroll(
        vstack![
            list(&vm.photos, |ph| {
                image(&ph.url).width(theme::PHOTO).height(theme::PHOTO).corner_radius(theme::RADIUS).clip()
            })
            .horizontal()
            .shows_indicators(false)
            .separator(vstack![].width(theme::SPACE_M))
            .content_padding_h(theme::SPACE_L)
            .height(theme::PHOTO),
            vstack![
                hstack![
                    vstack![
                        text(&vm.name).font(theme::TITLE).color(theme::INK),
                        hstack![
                            text(&vm.rating).font(theme::SMALL).color(theme::STAR),
                            text(&vm.reviews).apply(theme::muted),
                        ]
                        .gap(theme::SPACE_S),
                    ]
                    .gap(theme::SPACE_XS)
                    .flex(1.0),
                    pressable(heart(vm.favorite))
                        .hit_slop(theme::SPACE_S)
                        .accessibility_label(&vm.favorite_label)
                        .on_press(ui.send(ProductEvent::ToggleFavorite)),
                ]
                .align(Align::Start),
                hstack![
                    text(&vm.price).font(theme::BIG_PRICE).color(theme::INK),
                    show_if(vm.has_old_price, text(&vm.old_price).apply(theme::old_price)),
                ]
                .gap(theme::SPACE_S)
                .align(Align::Center),
                text(&vm.description).font(theme::BODY).color(theme::INK),
                button(&vm.cart_label)
                    .on_press(ui.send(ProductEvent::AddToCart))
                    .scale_when(vm.added, 1.04)
                    .animation(theme::BOUNCY),
                show_if(vm.added, text(tr!("Added to your cart")).apply(theme::muted))
                    .transition(Transition::Slide(Edge::Top))
                    .animation(theme::QUICK),
            ]
            .gap(theme::SPACE_M)
            .padding_h(theme::SPACE_L),
            text(tr!("You may also like")).font(theme::TITLE).color(theme::INK).padding_h(theme::SPACE_L),
            list(&vm.similar, |s| {
                pressable(
                    vstack![
                        image(&s.image_url).width(theme::SIMILAR).height(theme::SIMILAR).corner_radius(theme::RADIUS_S).clip(),
                        text(&s.name).font(theme::NAME).color(theme::INK).max_lines(1),
                        text(&s.price).font(theme::PRICE).color(theme::INK),
                    ]
                    .gap(theme::SPACE_XS)
                    .width(theme::SIMILAR),
                )
                .accessibility_label(&s.name)
                .on_press(ui.push_with(product, &s.id))
            })
            .horizontal()
            .shows_indicators(false)
            .separator(vstack![].width(theme::SPACE_M))
            .content_padding_h(theme::SPACE_L)
            .height(200.0),
        ]
        .gap(theme::SPACE_L)
        .padding_v(theme::SPACE_L),
    )
}

/// Every discounted product by category: sticky category headers, chips that jump to a category and
/// a scroll progress bar of the app's own (`on_scroll`).
#[rn::screen(logic = Deals)]
pub fn deals(vm: &DealsVm, ui: &Ui<DealsEvent>) -> View {
    ui.title(tr!("Deals"));
    let jump = ui.scroll_ref();
    vstack![
        progress_bar(vm.progress).tint(theme::SALE).background(theme::CHIP).height(3.0),
        list(&vm.chips, |c| {
            pressable(
                text(&c.label)
                    .font(theme::CHIP_TEXT)
                    .color(theme::INK)
                    .padding_h(theme::SPACE_L)
                    .padding_v(theme::SPACE_S)
                    .background(theme::CHIP)
                    .corner_radius(theme::PILL),
            )
            .on_press(jump.scroll_to_section(c.index, true))
        })
        .horizontal()
        .shows_indicators(false)
        .separator(vstack![].width(theme::SPACE_S))
        .content_padding_h(theme::SPACE_L)
        .height(theme::CHIPS),
        section_list(
            &vm.sections,
            |s| &s.rows,
            |s| {
                hstack![
                    text(&s.title).font(theme::TITLE).color(theme::INK).flex(1.0),
                    text(&s.count).apply(theme::muted),
                ]
                .align(Align::Center)
                .padding_v(theme::SPACE_S)
                .background(theme::PAGE)
            },
            |r| {
                pressable(
                    hstack![
                        image(&r.image_url).width(theme::THUMB).height(theme::THUMB).corner_radius(theme::RADIUS_S).clip(),
                        vstack![
                            text(&r.name).font(theme::NAME).color(theme::INK).max_lines(1),
                            text(&r.category).apply(theme::muted),
                            hstack![
                                text(&r.price).font(theme::PRICE).color(theme::INK),
                                text(&r.old_price).apply(theme::old_price),
                            ]
                            .gap(theme::SPACE_S)
                            .align(Align::Center),
                        ]
                        .gap(2.0)
                        .flex(1.0),
                        text(&r.discount)
                            .font(theme::CHIP_TEXT)
                            .color(theme::WHITE)
                            .padding_h(theme::SPACE_S)
                            .padding_v(theme::SPACE_XS)
                            .background(theme::SALE)
                            .corner_radius(theme::PILL),
                    ]
                    .gap(theme::SPACE_M)
                    .align(Align::Center)
                    .padding(theme::SPACE_M)
                    .apply(theme::card),
                )
                .accessibility_label(&r.name)
                .on_press(ui.push_with(product, &r.id))
            },
        )
        .header(text(&vm.count).apply(theme::muted).padding_v(theme::SPACE_XS))
        .separator(vstack![].height(theme::SPACE_M))
        .scroll_ref(&jump)
        .on_scroll(ui.send_with(DealsEvent::Scrolled))
        .content_padding_h(theme::SPACE_L)
        .flex(1.0),
    ]
    .gap(theme::SPACE_S)
}

/// The cart: lines with quantities, the subtotal and checkout.
#[rn::screen(logic = Cart)]
pub fn cart(vm: &CartVm, ui: &Ui<CartEvent>) -> View {
    ui.title(tr!("Cart"));
    ui.alert(
        vm.ordered,
        tr!("Thank you!"),
        tr!("This is a demo shop: nothing was charged."),
        tr!("OK"),
        ui.send(CartEvent::OrderSeen),
    );
    list(&vm.lines, |l| {
        hstack![
            image(&l.image_url).width(theme::THUMB).height(theme::THUMB).corner_radius(theme::RADIUS_S).clip(),
            vstack![
                text(&l.name).font(theme::NAME).color(theme::INK).max_lines(1),
                text(&l.price).apply(theme::muted),
                text(&l.total).font(theme::PRICE).color(theme::INK),
            ]
            .gap(2.0)
            .flex(1.0),
            hstack![
                pressable(text("−").font(theme::ICON).color(theme::INK).width(32.0).height(32.0).text_align(TextAlign::Center))
                    .accessibility_label(tr!("Less"))
                    .on_press(ui.send(CartEvent::Less(l.id.clone()))),
                text(&l.quantity).font(theme::PRICE).color(theme::INK),
                pressable(text("+").font(theme::ICON).color(theme::INK).width(32.0).height(32.0).text_align(TextAlign::Center))
                    .accessibility_label(tr!("More"))
                    .on_press(ui.send(CartEvent::More(l.id.clone()))),
            ]
            .gap(theme::SPACE_XS)
            .align(Align::Center)
            .padding_h(theme::SPACE_XS)
            .background(theme::CHIP)
            .corner_radius(theme::PILL),
        ]
        .gap(theme::SPACE_M)
        .align(Align::Center)
        .padding(theme::SPACE_M)
        .apply(theme::card)
    })
    .header(text(&vm.count).apply(theme::muted).padding_v(theme::SPACE_XS))
    .footer(
        vstack![
            hstack![
                text(tr!("Subtotal")).font(theme::BODY).color(theme::INK).flex(1.0),
                text(&vm.subtotal).font(theme::BIG_PRICE).color(theme::INK),
            ]
            .align(Align::Center),
            button(tr!("Check out")).enabled(vm.can_checkout).on_press(ui.send(CartEvent::Checkout)),
        ]
        .gap(theme::SPACE_M)
        .padding_v(theme::SPACE_L),
    )
    .empty(
        vstack![
            text(tr!("Your cart is empty")).font(theme::TITLE).color(theme::INK),
            text(tr!("Add something from the shop or the deals.")).apply(theme::muted),
        ]
        .gap(theme::SPACE_S)
        .align(Align::Center)
        .padding_v(theme::SPACE_XL),
    )
    .separator(vstack![].height(theme::SPACE_M))
    .content_padding(theme::SPACE_L)
}
