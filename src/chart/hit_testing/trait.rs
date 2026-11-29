use crate::chart::hit_testing::result::HitTestContext;
use apex_chart::hit_testing::HitResult;

pub trait HitTestable {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult>;
}
