use super::*;
use crate::{Nesting, SpliceFault, check_splice};
use paint_list_api::{ClipKind, LayerSpec, LayoutTransform, TransformKind, TransformSpec};

struct Scripted {
    cmds: Vec<PaintCmd>,
}

impl Leaf for Scripted {
    fn measure(&mut self, _known: SizeHint, _available: SizeHint) -> Size {
        BOX
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        for cmd in &self.cmds {
            cx.emit(cmd.clone());
        }
    }
    fn paint_dirty(&self) -> bool {
        true
    }
}

const BOX: Size = Size {
    width: 8.0,
    height: 6.0,
};

fn clip() -> PaintCmd {
    let mut cmds = Vec::new();
    PaintCx::new(&mut cmds, BOX).push_clip_rect(0.0, 0.0, 1.0, 1.0);
    cmds.remove(0)
}

fn dot() -> PaintCmd {
    let mut cmds = Vec::new();
    PaintCx::new(&mut cmds, BOX).fill_rect(-50.0, -50.0, 200.0, 200.0, ColorF::WHITE);
    cmds.remove(0)
}

fn layer() -> PaintCmd {
    PaintCmd::PushLayer(LayerSpec::default())
}

fn turned() -> PaintCmd {
    PaintCmd::PushTransform(TransformSpec {
        origin: LayoutPoint::new(0.0, 0.0),
        transform: LayoutTransform::identity(),
        kind: TransformKind::Standard,
    })
}

fn painted(cmds: Vec<PaintCmd>) -> RenderedLeaves {
    let mut registry = LeafRegistry::new();
    registry.insert(3, Box::new(Scripted { cmds }) as Box<dyn Leaf>);
    let mut out = RenderedLeaves::new();
    assert_eq!(registry.render_into(|_| Some(BOX), &mut out), 1);
    out
}

#[test]
fn a_leaf_paints_inside_its_own_box() {
    let out = painted(vec![dot()]);
    let [
        PaintCmd::PushClip(outer),
        PaintCmd::DrawRect(_),
        PaintCmd::PopClip,
    ] = out.get(3).unwrap()
    else {
        panic!("one clip around what the leaf painted");
    };
    let ClipKind::Rect(rect) = &outer.kind else {
        panic!("the clip is the box");
    };
    assert_eq!((rect.min.x, rect.min.y), (0.0, 0.0));
    assert_eq!((rect.max.x, rect.max.y), (BOX.width, BOX.height));
    assert!(out.refused().is_empty());
    assert!(painted(Vec::new()).get(3).unwrap().is_empty());
}

#[test]
fn an_unbalanced_leaf_is_refused_by_name_and_draws_nothing() {
    for (cmds, fault) in [
        (
            vec![dot(), PaintCmd::PopClip, dot()],
            SpliceFault::ClosesNothing {
                at: 1,
                kind: Nesting::Clip,
            },
        ),
        (
            vec![PaintCmd::PopClip, clip()],
            SpliceFault::ClosesNothing {
                at: 0,
                kind: Nesting::Clip,
            },
        ),
        (
            vec![clip(), clip(), PaintCmd::PopClip],
            SpliceFault::LeftOpen {
                kind: Nesting::Clip,
                count: 1,
            },
        ),
        (
            vec![clip(), turned(), PaintCmd::PopClip, PaintCmd::PopTransform],
            SpliceFault::ClosesAnother {
                at: 2,
                kind: Nesting::Clip,
                open: Nesting::Transform,
            },
        ),
        (
            vec![layer()],
            SpliceFault::LeftOpen {
                kind: Nesting::Layer,
                count: 1,
            },
        ),
    ] {
        let out = painted(cmds);
        assert!(out.get(3).unwrap().is_empty());
        let [refusal] = out.refused() else {
            panic!("one refusal");
        };
        assert_eq!((refusal.key, refusal.fault), (3, fault));
        assert!(refusal.leaf.ends_with("Scripted"), "{}", refusal.leaf);
    }
}

#[test]
fn nested_clips_transforms_and_layers_balance() {
    let nested = [
        clip(),
        turned(),
        layer(),
        dot(),
        PaintCmd::PopLayer,
        PaintCmd::PopTransform,
        PaintCmd::PopClip,
        PaintCmd::PopAllShadows,
    ];
    assert_eq!(check_splice(&nested), Ok(()));
}
