//! What the profile editor's Wishlist tab borrows from the Shop: the product behind a sku, its preview art and the
//! request for products no answer has delivered yet.

use super::Root;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div};

impl Root {
    /// Asks for the products of these skus (`requestProducts`), once each.
    pub(in crate::ui) fn editor_wishlist_need(&mut self, skus: &[String]) {
        self.shop_need_products(skus);
    }

    /// The square art of a sku's product (the card preview of the Shop at `size`), or `None` while it loads.
    pub(in crate::ui) fn editor_wishlist_preview(
        &mut self,
        sku: &str,
        size: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if sku == super::data::NITRO_TIER_2_SKU {
            return Some(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::ui::icon("settings_nitro", (size * 0.5).round(), "--text-strong"))
                    .into_any_element(),
            );
        }
        let product = self.shop_product(sku)?;
        Some(self.shop_preview(&product, "wishlist", size, false, false, window, cx))
    }
}
