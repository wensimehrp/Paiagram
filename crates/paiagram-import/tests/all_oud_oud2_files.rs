// SPDX-License-Identifier: MPL-2.0

use std::path::PathBuf;

use paiagram_import::{ImportType, make_world};
use rstest::rstest;

#[rstest]
fn all_oud2(#[files("../paiagram-oudia/test/**/*.oud2")] path: PathBuf) {
    let f = std::fs::read(&path).unwrap();
    let _world = make_world(&f, ImportType::OuDiaSecond).unwrap();
}

#[rstest]
fn all_oud(#[files("../paiagram-oudia/test/**/*.oud2")] path: PathBuf) {
    let f = std::fs::read(&path).unwrap();
    let _world = make_world(&f, ImportType::OuDia).unwrap();
}
