// SPDX-License-Identifier: MPL-2.0
use fluent::FluentResource;

fn make_fluent() {
    let _res = FluentResource::try_new("foo bar".into());
}
