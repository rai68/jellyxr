//! An X11 child window inside the JellyXR toplevel that mpv draws into (`--wid`).
//!
//! GTK4 cannot embed foreign windows, but X11 can: we create a plain black
//! child window on our own Xlib connection, keep it over a GTK widget's area,
//! and hand its id to mpv. Closing the connection destroys the window.

use gtk::prelude::*;
use std::os::raw::{c_char, c_int, c_uint, c_ulong, c_void};

#[link(name = "X11")]
unsafe extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut c_void;
    fn XCloseDisplay(dpy: *mut c_void) -> c_int;
    fn XCreateSimpleWindow(
        dpy: *mut c_void,
        parent: c_ulong,
        x: c_int,
        y: c_int,
        w: c_uint,
        h: c_uint,
        border_width: c_uint,
        border: c_ulong,
        background: c_ulong,
    ) -> c_ulong;
    fn XMapWindow(dpy: *mut c_void, w: c_ulong) -> c_int;
    fn XMoveResizeWindow(dpy: *mut c_void, w: c_ulong, x: c_int, y: c_int, width: c_uint, height: c_uint) -> c_int;
    fn XFlush(dpy: *mut c_void) -> c_int;
}

pub struct VideoHost {
    dpy: *mut c_void,
    pub xid: u64,
    geom: (i32, i32, i32, i32),
}

/// X11 window id of a GTK toplevel, if running on X11.
fn toplevel_xid(widget: &impl IsA<gtk::Widget>) -> Option<u64> {
    let native = widget.native()?;
    let surface = native.surface()?;
    let x11 = surface.downcast::<gdk_x11::X11Surface>().ok()?;
    Some(x11.xid() as u64)
}

/// Area of `widget` in the toplevel X window's coordinates.
fn area(widget: &gtk::Widget) -> Option<(i32, i32, i32, i32)> {
    let native = widget.native()?;
    let (ox, oy) = native.surface_transform();
    let p = widget.compute_point(&native, &gtk::graphene::Point::new(0.0, 0.0))?;
    let scale = widget.scale_factor();
    let (w, h) = (widget.width(), widget.height());
    if w < 2 || h < 2 {
        return None;
    }
    Some((
        ((p.x() as f64 + ox) * scale as f64).round() as i32,
        ((p.y() as f64 + oy) * scale as f64).round() as i32,
        w * scale,
        h * scale,
    ))
}

impl VideoHost {
    /// Create a child window covering `widget`. Returns None if not on X11.
    pub fn new(widget: &gtk::Widget) -> Option<VideoHost> {
        let parent = toplevel_xid(widget)?;
        let geom = area(widget)?;
        // SAFETY: plain Xlib calls on our own private connection.
        unsafe {
            let dpy = XOpenDisplay(std::ptr::null());
            if dpy.is_null() {
                return None;
            }
            let (x, y, w, h) = geom;
            let xid = XCreateSimpleWindow(dpy, parent as c_ulong, x, y, w as c_uint, h as c_uint, 0, 0, 0);
            if xid == 0 {
                XCloseDisplay(dpy);
                return None;
            }
            XMapWindow(dpy, xid);
            XFlush(dpy);
            Some(VideoHost { dpy, xid: xid as u64, geom })
        }
    }

    /// Follow `widget` when the window is resized.
    pub fn sync(&mut self, widget: &gtk::Widget) {
        let Some(g) = area(widget) else { return };
        if g != self.geom {
            self.geom = g;
            // SAFETY: valid display and window owned by us.
            unsafe {
                XMoveResizeWindow(self.dpy, self.xid as c_ulong, g.0, g.1, g.2 as c_uint, g.3 as c_uint);
                XFlush(self.dpy);
            }
        }
    }
}

impl Drop for VideoHost {
    fn drop(&mut self) {
        // SAFETY: closing the connection destroys the child window.
        unsafe {
            XCloseDisplay(self.dpy);
        }
    }
}
