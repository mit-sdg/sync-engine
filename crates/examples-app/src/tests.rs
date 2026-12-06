use std::collections::{HashMap, HashSet};

use crate::{featuring, post_publishing, publishing, surveying};

#[test]
fn published_rows_carry_their_stage_fields() {
    let item = publishing::ItemFields {
        status: publishing::ItemStatus::Published {
            published_at: publishing::values::Time(42),
        },
    };
    assert_eq!(item.status.kind(), publishing::Status::Published);
    let featured = featuring::FeaturedItem {
        featured_at: featuring::values::Time(43),
    };
    assert_eq!(featured.featured_at.0, 43);

    let post = post_publishing::Post {
        title: post_publishing::values::Title("First post".into()),
        status: post_publishing::PostStatus::Published {
            published_at: post_publishing::values::Time(1),
            timeliness: post_publishing::PublishedPostTimeliness::Late {
                reason: post_publishing::values::Title("Delayed".into()),
            },
        },
        prior: post_publishing::Status::Draft,
        preview: None,
        r#type: post_publishing::values::Time(2),
        nəşr_vaxtı: post_publishing::values::Time(3),
    };
    let _: Option<post_publishing::PostId> = post.preview;
    assert_eq!(post.status.kind(), post_publishing::Status::Published);
    let post_publishing::PostStatus::Published {
        published_at,
        timeliness,
    } = post.status
    else {
        panic!("expected a published post");
    };
    assert_eq!(published_at.0, 1);
    assert_eq!(timeliness.kind(), post_publishing::Timeliness::Late);

    let revision = post_publishing::Revision {
        status: post_publishing::RevisionStatus::Published {
            digest: post_publishing::values::Title("Revised".into()),
        },
    };
    assert_eq!(revision.status.kind(), post_publishing::Status::Published);
}

#[test]
fn identity_collections_and_fieldless_pair_choices_are_usable() {
    // These function bodies type-check insertions without manufacturing identities.
    let _choose = |response: &mut surveying::Response, option: surveying::Option| {
        let _: &mut HashSet<surveying::Option> = &mut response.chosen;
        response.chosen.insert(option);
    };
    let _tag = |settings: &mut post_publishing::Settings, tag: post_publishing::Tag| {
        let _: &mut HashMap<post_publishing::Tag, post_publishing::SettingsTag> =
            &mut settings.tags;
        settings.tags.insert(
            tag,
            post_publishing::SettingsTag {
                status: post_publishing::Status::Archived,
            },
        );
    };
    let settings = post_publishing::Settings {
        status: post_publishing::Status::Draft,
        tags: HashMap::new(),
    };
    assert!(settings.tags.is_empty());
    assert_eq!(std::mem::size_of::<engine::Ref>(), 16);
}
