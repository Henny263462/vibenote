use super::{Board, Tool};
use gpui::{
    App, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId, ElementInputHandler, Entity, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, LayoutId, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, ScrollEvent, Style, Window, relative,
};

pub struct Canvas(pub Entity<Board>);

impl Element for Canvas {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        self.0.update(cx, |board, cx| board.arrange(bounds, window, cx));
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.0.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);
        window.set_cursor_style(self.0.read(cx).cursor(), hitbox);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.0.update(cx, |board, cx| board.paint(window, cx));
        });
        let draws = !self.0.read(cx).is_doc() && self.0.read(cx).tool != Tool::Hand;
        crate::pointer::aim(self.0.downgrade(), bounds, window.scale_factor(), draws);
        self.listen(hitbox, window);
        let entity = self.0.clone();
        self.0.update(cx, |board, cx| {
            let view = cx.entity_id();
            let reach =
                move |cx: &mut App, work: &mut dyn FnMut(&mut crate::pictures::Pictures)| entity.update(cx, |board, _| work(&mut board.pictures));
            board.pictures.fetch(view, reach, cx);
        });
    }
}

impl Canvas {
    fn listen(&self, hitbox: &Hitbox, window: &mut Window) {
        let (board, area) = (self.0.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && area.is_hovered(window) {
                board.update(cx, |board, cx| board.down(event, window, cx));
                cx.stop_propagation();
            }
        });
        let (board, area) = (self.0.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && (board.read(cx).drag.is_some() || area.is_hovered(window)) {
                board.update(cx, |board, cx| board.moved(event, cx));
            }
        });
        let board = self.0.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && board.read(cx).drag.is_some() {
                board.update(cx, |board, cx| board.up(event, window, cx));
            }
        });
        let (board, area) = (self.0.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && area.should_handle_scroll(window) {
                board.update(cx, |board, cx| board.wheel(event, cx));
                cx.stop_propagation();
            }
        });
        let (board, area) = (self.0.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && area.is_hovered(window) {
                board.update(cx, |board, cx| board.zoom_to(board.view.zoom * (1. + event.delta), event.position, cx));
            }
        });
    }
}

impl Board {
    fn cursor(&self) -> CursorStyle {
        use super::hover::Over;
        match (&self.drag, self.tool) {
            (Some(super::Drag::Pan { .. }), _) => return CursorStyle::ClosedHand,
            (_, Tool::Hand) => return CursorStyle::OpenHand,
            _ if self.space => return CursorStyle::OpenHand,
            (_, Tool::Pen | Tool::Rub | Tool::Lasso | Tool::Form(_)) => return CursorStyle::Crosshair,
            _ => {}
        }
        match &self.over {
            Over::Nothing if self.is_doc() => CursorStyle::Arrow,
            Over::Nothing | Over::Text(_) | Over::Title => CursorStyle::IBeam,
            Over::Link(_) | Over::Check(..) => CursorStyle::PointingHand,
            Over::Grip(_) | Over::Thing(_) | Over::Stroke(_) | Over::Picked => CursorStyle::OpenHand,
            Over::Edge(_) => CursorStyle::ResizeLeftRight,
            Over::Corner(corner) if corner % 2 == 0 => CursorStyle::ResizeUpLeftDownRight,
            Over::Corner(_) => CursorStyle::ResizeUpRightDownLeft,
            Over::Turn => CursorStyle::OpenHand,
        }
    }
}
