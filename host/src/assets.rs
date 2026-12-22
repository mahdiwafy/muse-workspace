//! Gabungkan sumber saat kompilasi agar web tetap bisa dibuka tanpa npm atau CDN.

pub const JS: &[u8] = concat!(
    include_str!("../../web/js/core.js"),
    include_str!("../../web/js/icons.js"),
    include_str!("../../web/js/accounts.js"),
    include_str!("../../web/js/chat.js"),
    include_str!("../../web/js/live.js"),
    include_str!("../../web/js/groups.js"),
    include_str!("../../web/js/prompts.js"),
    include_str!("../../web/js/export.js"),
    include_str!("../../web/js/tasks.js"),
    include_str!("../../web/js/skills.js"),
    include_str!("../../web/js/explore.js"),
    include_str!("../../web/js/update.js"),
    include_str!("../../web/js/settings.js"),
    include_str!("../../web/js/peers.js"),
    include_str!("../../web/js/start.js"),
)
.as_bytes();

pub const CSS: &[u8] = concat!(
    include_str!("../../web/css/base.css"),
    include_str!("../../web/css/shell.css"),
    include_str!("../../web/css/accounts.css"),
    include_str!("../../web/css/chat.css"),
    include_str!("../../web/css/pages.css"),
    include_str!("../../web/css/explore.css"),
)
.as_bytes();
