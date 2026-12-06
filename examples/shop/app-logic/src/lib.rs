//! App logic of the shop example: a catalog of thousands of products, favorites and a cart. All
//! state, filtering and formatting live here; screens only display view models and navigate.
//!
//! The catalog is generated from a fixed seed, so every launch shows the same products (repeatable
//! measurements); product photos come from the network.
use locon::t;
use std::collections::BTreeSet;
use std::sync::{LazyLock, Mutex};

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");
// `realnative_logic::notify_ui()` and the query cache: data that arrives without an event reaches the UI.
realnative_logic::setup!();

/// Products in the catalog.
const CATALOG_SIZE: u32 = 3000;
/// Products the shop grid adds per page (`LoadMore`).
const PAGE: usize = 60;

const CATEGORIES: usize = 8;

fn category_name(n: usize) -> String {
    match n {
        0 => t!("Lamps"),
        1 => t!("Chairs"),
        2 => t!("Plants"),
        3 => t!("Ceramics"),
        4 => t!("Textiles"),
        5 => t!("Kitchen"),
        6 => t!("Audio"),
        _ => t!("Bags"),
    }
}
const ADJECTIVES: [&str; 16] = [
    "Nordic", "Soft", "Linen", "Oak", "Matte", "Woven", "Studio", "Coastal", "Amber", "Sage", "Terra", "Cloud",
    "Arc", "Pebble", "Dune", "Fjord",
];
const NOUNS: [[&str; 4]; 8] = [
    ["Desk Lamp", "Floor Lamp", "Pendant", "Table Light"],
    ["Lounge Chair", "Stool", "Dining Chair", "Armchair"],
    ["Monstera", "Olive Tree", "Fern", "Fiddle Leaf"],
    ["Vase", "Mug Set", "Bowl", "Planter"],
    ["Throw", "Cushion", "Rug", "Blanket"],
    ["Kettle", "Knife Set", "Pan", "Grinder"],
    ["Speaker", "Headphones", "Turntable", "Radio"],
    ["Tote", "Backpack", "Weekender", "Sling"],
];

struct Item {
    id: u32,
    name: String,
    category: usize,
    cents: u32,
    /// The price before the discount, when there is one.
    old_cents: Option<u32>,
    /// 35..=50 (3.5 .. 5.0 stars).
    rating: u32,
    reviews: u32,
}

/// SplitMix64: a small, fixed pseudo-random sequence (the same catalog on every launch).
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

static CATALOG: LazyLock<Vec<Item>> = LazyLock::new(|| {
    (0..CATALOG_SIZE)
        .map(|id| {
            let r = mix(u64::from(id) + 1);
            let category = (r % 8) as usize;
            let name = format!(
                "{} {}",
                ADJECTIVES[((r >> 8) % 16) as usize],
                NOUNS[category][((r >> 12) % 4) as usize]
            );
            let cents = (19 + (r >> 16) % 380) as u32 * 100 + if (r >> 24).is_multiple_of(2) { 0 } else { 99 };
            let old_cents = (r >> 28).is_multiple_of(3).then(|| cents + cents * (10 + ((r >> 32) % 40) as u32) / 100);
            Item {
                id,
                name,
                category,
                cents,
                old_cents,
                rating: 35 + ((r >> 40) % 16) as u32,
                reviews: 3 + ((r >> 44) % 2400) as u32,
            }
        })
        .collect()
});

#[derive(Default)]
struct Store {
    favorites: BTreeSet<u32>,
    /// Product id and quantity, in the order added.
    cart: Vec<(u32, u32)>,
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::default()));

fn price(cents: u32) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// A product photo (a fixed photo per product and size, from the network).
fn photo(id: u32, variant: u32, size: u32) -> String {
    format!("https://picsum.photos/seed/rn-shop-{id}-{variant}/{size}/{size}")
}

fn item(id: &str) -> Option<&'static Item> {
    CATALOG.get(id.parse::<usize>().ok()?)
}

fn rating(i: &Item) -> String {
    format!("★ {}.{}", i.rating / 10, i.rating % 10)
}

/// A product as a grid card.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ProductCard {
    pub id: String,
    pub name: String,
    pub price: String,
    pub old_price: String,
    pub has_old_price: bool,
    pub rating: String,
    pub image_url: String,
    pub favorite: bool,
    pub favorite_label: String,
}

fn card(i: &Item, store: &Store) -> ProductCard {
    let favorite = store.favorites.contains(&i.id);
    ProductCard {
        id: i.id.to_string(),
        name: i.name.clone(),
        price: price(i.cents),
        old_price: i.old_cents.map(price).unwrap_or_default(),
        has_old_price: i.old_cents.is_some(),
        rating: rating(i),
        image_url: photo(i.id, 0, 400),
        favorite,
        favorite_label: if favorite { t!("Remove from favorites") } else { t!("Add to favorites") },
    }
}

fn cart_count(store: &Store) -> u32 {
    store.cart.iter().map(|(_, q)| q).sum()
}

// ---------- shop: search, categories, the grid ----------

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct CategoryChip {
    pub id: String,
    pub label: String,
    pub selected: bool,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ShopVm {
    /// Which products are on screen: "Showing 13–24 of 3000".
    pub seen: String,
    pub search: String,
    pub categories: Vec<CategoryChip>,
    pub products: Vec<ProductCard>,
    pub count: String,
    pub cart: String,
    pub can_load_more: bool,
    pub loaded_fraction: f64,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum ShopEvent {
    /// The first and last product on screen (the grid reports them).
    Seen(Seen),
    Search(String),
    Category(String),
    ToggleFavorite(String),
    LoadMore,
}

/// Visible rows of a list (indexes).
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub first: i64,
    pub last: i64,
}

#[derive(Default)]
struct ShopState {
    /// Visible products (indexes), `None` until the grid reports them.
    seen: Option<(i64, i64)>,
    search: String,
    /// `None`: all categories.
    category: Option<usize>,
    shown: usize,
}

#[derive(uniffi::Object)]
pub struct Shop {
    state: Mutex<ShopState>,
}

impl Default for Shop {
    fn default() -> Self {
        Self { state: Mutex::new(ShopState { shown: PAGE, ..Default::default() }) }
    }
}

#[uniffi::export]
impl Shop {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn view(&self) -> ShopVm {
        let st = self.state.lock().unwrap();
        let store = STORE.lock().unwrap();
        let query = st.search.trim().to_lowercase();
        let matching: Vec<&Item> = CATALOG
            .iter()
            .filter(|i| st.category.is_none_or(|c| i.category == c))
            .filter(|i| query.is_empty() || i.name.to_lowercase().contains(&query))
            .collect();
        let mut categories = vec![CategoryChip { id: "all".into(), label: t!("All"), selected: st.category.is_none() }];
        categories.extend((0..CATEGORIES).map(|n| CategoryChip {
            id: n.to_string(),
            label: category_name(n),
            selected: st.category == Some(n),
        }));
        let seen = match st.seen {
            Some((first, last)) if first >= 0 => t!(
                "Showing {first}–{last} of {count}",
                first = first + 1,
                last = last + 1,
                count = matching.len()
            ),
            _ => String::new(),
        };
        let loaded = st.shown.min(matching.len());
        ShopVm {
            seen,
            search: st.search.clone(),
            categories,
            products: matching.iter().take(st.shown).map(|i| card(i, &store)).collect(),
            count: t!("{count} products", count = matching.len()),
            cart: t!("Cart: {count}", count = cart_count(&store)),
            can_load_more: loaded < matching.len(),
            loaded_fraction: if matching.is_empty() { 0.0 } else { loaded as f64 / matching.len() as f64 },
        }
    }

    pub fn handle(&self, event: ShopEvent) -> ShopVm {
        {
            let mut st = self.state.lock().unwrap();
            match event {
                ShopEvent::Search(s) => {
                    st.search = s;
                    st.shown = PAGE;
                }
                ShopEvent::Category(id) => {
                    st.category = id.parse().ok().filter(|c| *c < CATEGORIES);
                    st.shown = PAGE;
                }
                ShopEvent::ToggleFavorite(id) => toggle_favorite(&id),
                ShopEvent::LoadMore => st.shown += PAGE,
                ShopEvent::Seen(s) => st.seen = Some((s.first, s.last)),
            }
        }
        self.view()
    }
}

fn toggle_favorite(id: &str) {
    if let Some(i) = item(id) {
        let mut store = STORE.lock().unwrap();
        if !store.favorites.remove(&i.id) {
            store.favorites.insert(i.id);
        }
    }
}

// ---------- discover: shelves of products, each scrolling sideways ----------

/// Products per shelf.
const SHELF: usize = 30;

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Shelf {
    pub id: String,
    pub title: String,
    pub products: Vec<ProductCard>,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DiscoverVm {
    pub shelves: Vec<Shelf>,
    /// Quick picks: a grid of two rows that scrolls sideways.
    pub quick: Vec<ProductCard>,
    pub refreshing: bool,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum DiscoverEvent {
    ToggleFavorite(String),
    /// Pull to refresh: other products on every shelf.
    Refresh,
}

#[derive(uniffi::Object, Default)]
pub struct Discover {
    /// Refreshes so far: each one starts the shelves further into their products.
    round: Mutex<usize>,
}

#[uniffi::export]
impl Discover {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    /// Three shelves per category: the best rated, the newest (highest ids) and those under $100.
    pub fn view(&self) -> DiscoverVm {
        let round = *self.round.lock().unwrap();
        let store = STORE.lock().unwrap();
        let mut shelves = vec![];
        for c in 0..CATEGORIES {
            let mut all: Vec<&Item> = CATALOG.iter().filter(|i| i.category == c).collect();
            let name = category_name(c);
            let mut shelf = |kind: &str, title: String, items: Vec<&Item>| {
                let skip = (round * 7) % items.len().max(1);
                shelves.push(Shelf {
                    id: format!("{kind}-{c}"),
                    title,
                    products: items.iter().cycle().skip(skip).take(SHELF.min(items.len())).map(|i| card(i, &store)).collect(),
                });
            };
            all.sort_by(|a, b| b.rating.cmp(&a.rating).then(b.reviews.cmp(&a.reviews)));
            shelf("best", t!("Best rated: {category}", category = name.clone()), all.clone());
            all.sort_by_key(|a| std::cmp::Reverse(a.id));
            shelf("new", t!("New: {category}", category = name.clone()), all.clone());
            all.retain(|i| i.cents < 10_000);
            shelf("under", t!("Under $100: {category}", category = name), all);
        }
        // Each refresh brings a shelf of new arrivals on top.
        for r in (1..=round).rev() {
            let items: Vec<&Item> = CATALOG.iter().skip(r * 37 % 2000).step_by(5).take(SHELF).collect();
            shelves.insert(0, Shelf {
                id: format!("arrivals-{r}"),
                title: t!("Just in: drop {number}", number = r),
                products: items.iter().map(|i| card(i, &store)).collect(),
            });
        }
        DiscoverVm { shelves, quick: CATALOG.iter().rev().take(24).map(|i| card(i, &store)).collect(), refreshing: false }
    }

    pub fn handle(&self, event: DiscoverEvent) -> DiscoverVm {
        match event {
            DiscoverEvent::ToggleFavorite(id) => toggle_favorite(&id),
            DiscoverEvent::Refresh => *self.round.lock().unwrap() += 1,
        }
        self.view()
    }
}

// ---------- product ----------

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Photo {
    pub id: String,
    pub url: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ProductVm {
    pub id: String,
    pub name: String,
    pub category: String,
    pub price: String,
    pub old_price: String,
    pub has_old_price: bool,
    pub rating: String,
    pub reviews: String,
    pub description: String,
    pub photos: Vec<Photo>,
    pub favorite: bool,
    pub favorite_label: String,
    /// "Add to cart", or how many are in it.
    pub cart_label: String,
    /// Just added: the button celebrates.
    pub added: bool,
    pub similar: Vec<ProductCard>,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum ProductEvent {
    ToggleFavorite,
    AddToCart,
    Settled,
}

#[derive(uniffi::Object)]
pub struct ProductDetail {
    id: String,
    added: Mutex<bool>,
}

#[uniffi::export]
impl ProductDetail {
    #[uniffi::constructor]
    pub fn new(id: String) -> Self {
        Self { id, added: Mutex::new(false) }
    }

    pub fn view(&self) -> ProductVm {
        let store = STORE.lock().unwrap();
        let Some(i) = item(&self.id) else {
            return ProductVm {
                id: self.id.clone(),
                name: t!("Not found"),
                category: String::new(),
                price: String::new(),
                old_price: String::new(),
                has_old_price: false,
                rating: String::new(),
                reviews: String::new(),
                description: String::new(),
                photos: vec![],
                favorite: false,
                favorite_label: String::new(),
                cart_label: String::new(),
                added: false,
                similar: vec![],
            };
        };
        let favorite = store.favorites.contains(&i.id);
        let in_cart = store.cart.iter().find(|(id, _)| *id == i.id).map_or(0, |(_, q)| *q);
        let r = mix(u64::from(i.id) + 7);
        ProductVm {
            id: self.id.clone(),
            name: i.name.clone(),
            category: category_name(i.category),
            price: price(i.cents),
            old_price: i.old_cents.map(price).unwrap_or_default(),
            has_old_price: i.old_cents.is_some(),
            rating: rating(i),
            reviews: t!("{count} reviews", count = i.reviews),
            description: t!(
                "Made to last and easy to live with. The {name} is designed in small batches, finished by hand and checked twice before it ships. Free returns within 30 days.",
                name = i.name.clone()
            ),
            photos: (0..4).map(|v| Photo { id: v.to_string(), url: photo(i.id, v, 800) }).collect(),
            favorite,
            favorite_label: if favorite { t!("Remove from favorites") } else { t!("Add to favorites") },
            cart_label: if in_cart == 0 { t!("Add to cart") } else { t!("In cart: {count}", count = in_cart) },
            added: *self.added.lock().unwrap(),
            // Others of the same category, picked from the product's own sequence.
            similar: (0..10)
                .map(|n| (r >> (n * 5)) as usize % CATALOG.len())
                .filter_map(|n| CATALOG.iter().skip(n).find(|o| o.category == i.category && o.id != i.id))
                .map(|o| card(o, &store))
                .fold(Vec::<ProductCard>::new(), |mut v, c| {
                    if !v.iter().any(|x| x.id == c.id) {
                        v.push(c);
                    }
                    v
                }),
        }
    }

    pub fn handle(&self, event: ProductEvent) -> ProductVm {
        match event {
            ProductEvent::ToggleFavorite => toggle_favorite(&self.id),
            ProductEvent::AddToCart => {
                if let Some(i) = item(&self.id) {
                    let mut store = STORE.lock().unwrap();
                    match store.cart.iter_mut().find(|(id, _)| *id == i.id) {
                        Some((_, q)) => *q += 1,
                        None => store.cart.push((i.id, 1)),
                    }
                    *self.added.lock().unwrap() = true;
                }
            }
            ProductEvent::Settled => *self.added.lock().unwrap() = false,
        }
        self.view()
    }
}

// ---------- deals: one long list ----------

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DealRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub price: String,
    pub old_price: String,
    pub discount: String,
    pub image_url: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DealSection {
    pub id: String,
    pub title: String,
    pub count: String,
    pub rows: Vec<DealRow>,
}

/// A category to jump to.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DealChip {
    pub id: String,
    pub label: String,
    /// The section's index.
    pub index: i64,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DealsVm {
    pub sections: Vec<DealSection>,
    pub chips: Vec<DealChip>,
    pub count: String,
    /// How far the list is scrolled, 0 ..= 1 (a bar of the app's own).
    pub progress: f64,
}

/// Scroll metrics the deals list reports.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct DealsScroll {
    pub y: f64,
    pub content_height: f64,
    pub viewport_height: f64,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum DealsEvent {
    Scrolled(DealsScroll),
}

#[derive(uniffi::Object, Default)]
pub struct Deals {
    progress: Mutex<f64>,
}

#[uniffi::export]
impl Deals {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    /// Every discounted product by category, the biggest discount first.
    pub fn view(&self) -> DealsVm {
        let mut deals: Vec<(&Item, u32)> = CATALOG
            .iter()
            .filter_map(|i| i.old_cents.map(|old| (i, 100 - i.cents * 100 / old)))
            .collect();
        deals.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.id.cmp(&b.0.id)));
        let total = deals.len();
        let sections: Vec<DealSection> = (0..CATEGORIES)
            .map(|c| {
                let rows: Vec<DealRow> = deals
                    .iter()
                    .filter(|(i, _)| i.category == c)
                    .map(|(i, off)| DealRow {
                        id: i.id.to_string(),
                        name: i.name.clone(),
                        category: category_name(i.category),
                        price: price(i.cents),
                        old_price: i.old_cents.map(price).unwrap_or_default(),
                        discount: format!("−{off}%"),
                        image_url: photo(i.id, 0, 200),
                    })
                    .collect();
                DealSection {
                    id: c.to_string(),
                    title: category_name(c),
                    count: t!("{count} deals", count = rows.len()),
                    rows,
                }
            })
            .collect();
        DealsVm {
            chips: sections
                .iter()
                .enumerate()
                .map(|(n, s)| DealChip { id: s.id.clone(), label: s.title.clone(), index: n as i64 })
                .collect(),
            sections,
            count: t!("{count} deals", count = total),
            progress: *self.progress.lock().unwrap(),
        }
    }

    pub fn handle(&self, event: DealsEvent) -> DealsVm {
        match event {
            DealsEvent::Scrolled(m) => {
                let range = m.content_height - m.viewport_height;
                *self.progress.lock().unwrap() = if range > 0.0 { (m.y / range).clamp(0.0, 1.0) } else { 0.0 };
            }
        }
        self.view()
    }
}

// ---------- cart ----------

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct CartLine {
    pub id: String,
    pub name: String,
    pub price: String,
    pub quantity: String,
    pub total: String,
    pub image_url: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct CartVm {
    pub lines: Vec<CartLine>,
    pub count: String,
    pub subtotal: String,
    pub can_checkout: bool,
    pub ordered: bool,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum CartEvent {
    More(String),
    Less(String),
    Checkout,
    OrderSeen,
}

#[derive(uniffi::Object, Default)]
pub struct Cart {
    ordered: Mutex<bool>,
}

#[uniffi::export]
impl Cart {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn view(&self) -> CartVm {
        let store = STORE.lock().unwrap();
        let lines: Vec<CartLine> = store
            .cart
            .iter()
            .filter_map(|(id, q)| CATALOG.get(*id as usize).map(|i| (i, *q)))
            .map(|(i, q)| CartLine {
                id: i.id.to_string(),
                name: i.name.clone(),
                price: price(i.cents),
                quantity: q.to_string(),
                total: price(i.cents * q),
                image_url: photo(i.id, 0, 200),
            })
            .collect();
        let subtotal: u32 = store
            .cart
            .iter()
            .filter_map(|(id, q)| CATALOG.get(*id as usize).map(|i| i.cents * q))
            .sum();
        CartVm {
            count: t!("{count} items", count = cart_count(&store)),
            subtotal: price(subtotal),
            can_checkout: !lines.is_empty(),
            lines,
            ordered: *self.ordered.lock().unwrap(),
        }
    }

    pub fn handle(&self, event: CartEvent) -> CartVm {
        {
            let mut store = STORE.lock().unwrap();
            match event {
                CartEvent::More(id) => {
                    if let Some((_, q)) = store.cart.iter_mut().find(|(i, _)| i.to_string() == id) {
                        *q += 1;
                    }
                }
                CartEvent::Less(id) => {
                    if let Some(pos) = store.cart.iter().position(|(i, _)| i.to_string() == id) {
                        if store.cart[pos].1 > 1 {
                            store.cart[pos].1 -= 1;
                        } else {
                            store.cart.remove(pos);
                        }
                    }
                }
                CartEvent::Checkout => {
                    store.cart.clear();
                    *self.ordered.lock().unwrap() = true;
                }
                CartEvent::OrderSeen => *self.ordered.lock().unwrap() = false,
            }
        }
        self.view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_is_the_same_every_time() {
        assert_eq!(CATALOG.len(), CATALOG_SIZE as usize);
        let first = &CATALOG[0];
        assert_eq!((first.id, first.name.as_str()), (0, CATALOG[0].name.as_str()));
        assert_eq!(mix(1), mix(1));
        assert!(CATALOG.iter().all(|i| (35..=50).contains(&i.rating) && i.cents >= 1900));
        assert!(CATALOG.iter().filter(|i| i.old_cents.is_some()).count() > 500);
    }

    #[test]
    fn the_shop_filters_and_pages() {
        let shop = Shop::new();
        let vm = shop.view();
        assert_eq!(vm.products.len(), PAGE);
        assert_eq!(vm.count, "3000 products");
        assert!(vm.can_load_more);
        assert_eq!(vm.loaded_fraction, 0.02);
        let vm = shop.handle(ShopEvent::LoadMore);
        assert_eq!(vm.products.len(), 2 * PAGE);
        assert_eq!(vm.loaded_fraction, 0.04);
        let vm = shop.handle(ShopEvent::Category("2".into()));
        assert!(vm.categories[3].selected && vm.products.len() == PAGE);
        let vm = shop.handle(ShopEvent::Search("fern".into()));
        assert!(!vm.products.is_empty() && vm.products.iter().all(|p| p.name.contains("Fern")), "{vm:?}");
        let vm = shop.handle(ShopEvent::Search("no-matching-product".into()));
        assert!(vm.products.is_empty() && !vm.can_load_more);
        assert_eq!(vm.loaded_fraction, 0.0);
    }

    #[test]
    fn a_product_goes_into_the_cart_and_out_again() {
        let p = ProductDetail::new("42".into());
        let vm = p.handle(ProductEvent::AddToCart);
        assert!(vm.added && vm.cart_label == "In cart: 1" && vm.photos.len() == 4);
        assert!(!vm.similar.is_empty() && vm.similar.iter().all(|s| s.id != "42"));
        let cart = Cart::new();
        let vm = cart.handle(CartEvent::More("42".into()));
        assert_eq!(vm.lines[0].quantity, "2");
        cart.handle(CartEvent::Less("42".into()));
        let vm = cart.handle(CartEvent::Less("42".into()));
        assert!(vm.lines.is_empty() && !vm.can_checkout);
    }

    #[test]
    fn deals_come_by_category_biggest_discount_first_and_scrolling_moves_the_bar() {
        let deals = Deals::new();
        let vm = deals.view();
        assert_eq!((vm.sections.len(), vm.chips.len()), (CATEGORIES, CATEGORIES));
        assert!(vm.sections.iter().map(|s| s.rows.len()).sum::<usize>() > 500);
        for s in &vm.sections {
            let off: Vec<u32> =
                s.rows.iter().map(|r| r.discount.trim_start_matches('−').trim_end_matches('%').parse().unwrap()).collect();
            assert!(off.windows(2).all(|w| w[0] >= w[1]));
        }
        let vm = deals.handle(DealsEvent::Scrolled(DealsScroll { y: 500.0, content_height: 2000.0, viewport_height: 1000.0 }));
        assert_eq!(vm.progress, 0.5);
    }

    #[test]
    fn the_shop_says_which_products_are_on_screen() {
        let shop = Shop::new();
        assert_eq!(shop.view().seen, "");
        let vm = shop.handle(ShopEvent::Seen(Seen { first: 12, last: 23 }));
        assert_eq!(vm.seen, "Showing 13–24 of 3000");
    }

    #[test]
    fn discover_has_three_full_shelves_per_category_and_refresh_changes_them() {
        let d = Discover::new();
        let before = d.view();
        assert_eq!(before.shelves.len(), CATEGORIES * 3);
        assert!(before.shelves.iter().all(|s| s.products.len() == SHELF));
        let after = d.handle(DiscoverEvent::Refresh);
        // New arrivals on top, the other shelves moved on.
        assert_eq!((after.shelves.len(), after.shelves[0].id.as_str()), (CATEGORIES * 3 + 1, "arrivals-1"));
        assert_ne!(before.shelves[0].products[0].id, after.shelves[1].products[0].id);
    }
}
