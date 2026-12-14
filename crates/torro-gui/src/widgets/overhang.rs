//! A control at the end of a row that reaches past the row's edge padding by its own inner padding
//! ([`super::flush_end`], issue #1054): a borderless button's word or icon then stands on the edge, as
//! far from the frame as the mark at the row's start, while its hover surface keeps its padding.
//!
//! Iced has no negative margin, so this wrapper lays its content out at its own width, reports `by`
//! less, and leaves the content at its start: the last `by` points lie over the padding beside it.
//! Nothing clips them there – the padding belongs to the same row (as for `panel::bleed`).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

/// `content`, reported `by` narrower than it is, so it reaches `by` past its right edge.
pub(super) struct Overhang<'a, M> {
    pub(super) content: Element<'a, M>,
    pub(super) by: f32,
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
        let inner = layout::Limits::new(Size::new(0.0, limits.min().height), Size::new(wide, max.height));
        let child = self.content.as_widget_mut().layout(tree, renderer, &inner);
        let size = Size::new(reported(child.size().width, self.by), child.size().height);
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
}
