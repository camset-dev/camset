//! What the pages show: the welcome and Main pages, the Menu and its rows, a row's detail, Compare, Memories, My Menu,
//! and Expert mode's pages.

pub(crate) mod camera_panels;
pub(crate) mod checklists;
pub(crate) mod compare;
pub(crate) mod compare_active;
pub(crate) mod customize;
pub(crate) mod detail;
pub(crate) mod compare_view;
pub(crate) mod expert;
pub(crate) mod ftp;
pub(crate) mod guides;
pub(crate) mod image_quality;
pub(crate) mod main_page;
pub(crate) mod memories;
pub(crate) mod menu;
pub(crate) mod menu_view;
pub(crate) mod mymenu;
#[cfg(test)]
pub(crate) mod colcopy_tests;   // acceptance tests for the saved-mode copy design of Compare's columns
#[cfg(test)]
pub(crate) mod compare_tests;
#[cfg(test)]
pub(crate) mod menu_tests;
#[cfg(test)]
pub(crate) mod menu_view_tests;

pub(crate) use compare::*;
pub(crate) use detail::*;
pub(crate) use expert::*;
pub(crate) use menu::*;
pub(crate) use mymenu::*;
