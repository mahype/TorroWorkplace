//! A control at the end of a row that reaches past the row's edge padding by its own inner padding
//! ([`super::flush_end`], issue #1054): a borderless button's word or icon then stands on the edge, as
//! far from the frame as the mark at the row's start, while its hover surface keeps its padding.
//!
//! Iced has no negative margin, so this wrapper lays its content out at its own width, reports `by`
//! less, and leaves the content at its start: the last `by` points lie over the padding beside it.
//! Nothing clips them there – the padding belongs to the same row (as for `panel::bleed`).
//!
//! The same wrapper reaches above and below as well ([`super::overreach`]): a page's name on two lines in a header
//! whose controls are held to 28 points stands `tall` past the top and the bottom of the room it reports, in the
//! air of the top row around them (issue #1054, the designer's round 1 of #1063).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

/// `content`, reported `by` narrower than it is, so it reaches `by` past its right edge, and `tall` lower, so it
/// reaches `tall` past its top and its bottom.
pub(super) struct Overhang<'a, M> {
    pub(super) content: Element<'a, M>,
    pub(super) by: f32,
    pub(super) tall: f32,
}

/// The width this wrapper reports for content `width` wide that reaches `by` past it: never below
/// nothing, and an unbounded width stays unbounded.
pub(super) fn reported(width: f32, by: f32) -> f32 {
    if width.is_finite() { (width - by.max(0.0)).max(0.0) } else { width }
}

impl<M> Widget<M, Theme, Renderer> for Overhang<'_, M> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        // Only content of its own width can reach past it; filling content keeps its room.
        Size::new(Length::Shrink, self.content.as_widget().size().height)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        // The content may use the room of the overhang too.
        let max = limits.max();
        let wide = if max.width.is_finite() { max.width + self.by.max(0.0) } else { max.width };
        let tall = self.tall.max(0.0);
        let high = if max.height.is_finite() { max.height + 2.0 * tall } else { max.height };
        let inner = layout::Limits::new(Size::new(0.0, limits.min().height), Size::new(wide, high));
        let child = self.content.as_widget_mut().layout(tree, renderer, &inner);
        let size = Size::new(reported(child.size().width, self.by), reported(child.size().height, 2.0 * tall));
        // Half of what it reports less stands above its top: the content keeps its middle.
        let lifted = (child.size().height - size.height) / 2.0;
        let child = child.move_to(iced::Point::new(0.0, -lifted));
        layout::Node::with_children(limits.resolve(Length::Shrink, Length::Shrink, size), vec![child])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        if let Some(child) = layout.children().next() {
            self.content.as_widget_mut().operate(tree, child, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Some(child) = layout.children().next() {
            self.content.as_widget_mut().update(tree, event, child, cursor, renderer, clipboard, shell, viewport);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        layout.children().next().map_or(mouse::Interaction::None, |child| {
            self.content.as_widget().mouse_interaction(tree, child, cursor, viewport, renderer)
        })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(child) = layout.children().next() {
            self.content.as_widget().draw(tree, renderer, theme, style, child, cursor, viewport);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let child = layout.children().next()?;
        self.content.as_widget_mut().overlay(tree, child, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Overhang<'a, M>> for Element<'a, M> {
    fn from(overhang: Overhang<'a, M>) -> Self {
        Element::new(overhang)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reported_width_is_the_overhang_less() {
        assert_eq!(reported(100.0, 12.0), 88.0);
        assert_eq!(reported(8.0, 12.0), 0.0, "never below nothing");
        assert_eq!(reported(100.0, -3.0), 100.0, "a negative overhang is none");
        assert!(reported(f32::INFINITY, 12.0).is_infinite());
    }

    /// Laid out (the review of #1063): the content keeps its start and its own width, so it reaches past the room the
    /// row gives it; two lines of a header's name reach as far above their room as below it.
    #[test]
    fn the_content_reaches_past_the_room_it_reports() {
        use iced::widget::{Id, container, row, space};
        use iced_test::selector::id;
        let _one = crate::shell::tests::one_simulator();
        let ids = ["outer", "inner", "after", "held"].map(Id::new);
        let [outer, inner, after, held] = ids.clone();
        let button = container(space().width(60.0).height(20.0)).id(inner);
        let button: Element<'_, ()> = Overhang { content: button.into(), by: 12.0, tall: 0.0 }.into();
        let words = vec!["Model Context Protocol".to_string(), "server".to_string()];
        let name = super::super::head_lines::<()>(words, crate::typo::body_strong(), crate::theme::text);
        let name = container(name).id(held);
        let view = row![
            container(button).id(outer),
            container(space().width(10.0).height(10.0)).id(after),
            container(name).max_height(28.0),
        ];
        let view = container(view).padding(10.0);
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), Size::new(600.0, 100.0), view);
        let mut bounds = |which: &Id| ui.find(id(which.clone())).expect("laid out").bounds();
        let (outer, inner, after) = (bounds(&ids[0]), bounds(&ids[1]), bounds(&ids[2]));
        assert_eq!((inner.x, inner.width), (outer.x, 60.0), "at its start, as wide as it is");
        assert_eq!(outer.width, 48.0, "the row counts 12 less");
        assert_eq!(after.x, inner.x + inner.width - 12.0, "so it reaches 12 over what follows");
        let held = bounds(&ids[3]);
        assert_eq!(held.height, 28.0, "two lines take the controls' height");
        let first = ui.find("Model Context Protocol").expect("the first line").bounds();
        let second = ui.find("server").expect("the second line").bounds();
        let line = super::super::HEAD_LINE;
        assert_eq!(first.y, held.y - (2.0 * line - 28.0) / 2.0, "half of the rest above");
        assert_eq!(second.y + second.height, held.y + held.height + (2.0 * line - 28.0) / 2.0, "half of it below");
    }
}
