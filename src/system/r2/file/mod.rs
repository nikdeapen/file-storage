pub(crate) use r2_read_op::*;
pub(crate) use r2_write_op::*;

mod r2_read_op;
mod r2_write_op;

mod copy_to;
mod delete;
mod exists;
mod get_object;
mod metadata;
mod read;
mod write;
