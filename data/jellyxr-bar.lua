-- JellyXR control bar for mpv.
-- Drawn over the bottom of the video in JellyXR's style and operated with the
-- mouse / VR laser pointer only (no keyboard needed). Replaces mpv's OSC.

local mp = require "mp"

local ov = mp.create_osd_overlay("ass-events")
local HIDE_AFTER = 3.0
local FONT = "Adwaita Sans"

local st = {
    visible = true,
    last_move = mp.get_time(),
    dragging = false,
    drag_frac = nil,
    mx = -1, my = -1, hover = false,
    hold_until = 0,
}
local hit = { buttons = {}, seek = nil, top = math.huge, head = -1 }

-- ---------- helpers ----------

local function col(hex) -- "#RRGGBB" -> ASS "&HBBGGRR&"
    return "&H" .. hex:sub(6, 7) .. hex:sub(4, 5) .. hex:sub(2, 3) .. "&"
end

local function fmt(t)
    if not t or t < 0 then t = 0 end
    t = math.floor(t)
    local h, m, s = math.floor(t / 3600), math.floor(t / 60) % 60, t % 60
    if h > 0 then return string.format("%d:%02d:%02d", h, m, s) end
    return string.format("%d:%02d", m, s)
end

local function esc(s)
    s = tostring(s or ""):gsub("\\", "\\\\"):gsub("{", "\\{"):gsub("}", "\\}"):gsub("\n", " ")
    return s
end

local function rrect(x0, y0, x1, y1, r)
    r = math.min(r, (x1 - x0) / 2, (y1 - y0) / 2)
    local k = r * 0.4477
    return string.format(
        "m %d %d l %d %d b %d %d %d %d %d %d l %d %d b %d %d %d %d %d %d " ..
        "l %d %d b %d %d %d %d %d %d l %d %d b %d %d %d %d %d %d",
        x0 + r, y0, x1 - r, y0, x1 - k, y0, x1, y0 + k, x1, y0 + r,
        x1, y1 - r, x1, y1 - k, x1 - k, y1, x1 - r, y1,
        x0 + r, y1, x0 + k, y1, x0, y1 - k, x0, y1 - r,
        x0, y0 + r, x0, y0 + k, x0 + k, y0, x0 + r, y0)
end

local function shape(path, color, alpha)
    return string.format("{\\an7\\pos(0,0)\\bord0\\shad0\\1c%s\\1a&H%s&\\p1}%s{\\p0}",
        col(color), alpha or "00", path)
end

local function text(x, y, an, size, color, bold, s)
    return string.format("{\\an%d\\pos(%d,%d)\\fn%s\\fs%d\\b%d\\bord0\\shad0\\1c%s\\1a&H00&}%s",
        an, x, y, FONT, size, bold and 1 or 0, col(color), s)
end

local function inside(r, x, y)
    return r and x >= r.x0 and x <= r.x1 and y >= r.y0 and y <= r.y1
end

local function track_label(kind)
    local t = mp.get_property_native("current-tracks/" .. kind)
    if not t then return "Off" end
    local s = t.lang or t.title or ("#" .. tostring(t.id or "?"))
    if #s > 12 then s = s:sub(1, 12) end
    return s:upper()
end

-- ---------- drawing ----------

local function icon(kind, cx, cy, s, color)
    if kind == "pause" then
        local w, h, g = 7 * s, 24 * s, 6 * s
        return shape(rrect(cx - g / 2 - w, cy - h / 2, cx - g / 2, cy + h / 2, 2 * s), color) .. "\n" ..
            shape(rrect(cx + g / 2, cy - h / 2, cx + g / 2 + w, cy + h / 2, 2 * s), color)
    elseif kind == "play" then
        local h = 24 * s
        return shape(string.format("m %d %d l %d %d l %d %d", cx - 8 * s, cy - h / 2, cx + 12 * s, cy,
            cx - 8 * s, cy + h / 2), color)
    elseif kind == "stop" then
        local h = 20 * s
        return shape(rrect(cx - h / 2, cy - h / 2, cx + h / 2, cy + h / 2, 3 * s), color)
    end
    return ""
end

local function render()
    local w, h = mp.get_osd_size()
    if not w or w <= 0 or h <= 0 then return end
    ov.res_x, ov.res_y = w, h
    if not st.visible then
        hit = { buttons = {}, seek = nil, top = math.huge, head = -1 }
        ov.data = ""
        ov:update()
        return
    end

    local S = math.max(0.7, math.min(2.0, h / 820))
    local pad = math.floor(24 * S)
    local btn_h = math.floor(64 * S)
    local top = h - (pad + 34 * S + 56 * S + btn_h + pad)
    local ev = {}

    local pos = mp.get_property_number("time-pos")
    local dur = mp.get_property_number("duration")
    local paused = mp.get_property_bool("pause")
    local title = mp.get_property("media-title") or ""
    if #title > 90 then title = title:sub(1, 88) .. "…" end

    -- background + accent line
    ev[#ev + 1] = shape(string.format("m 0 %d l %d %d l %d %d l 0 %d", top, w, top, w, h, h), "#0F1216", "18")
    ev[#ev + 1] = shape(string.format("m 0 %d l %d %d l %d %d l 0 %d", top, w, top, w, top + 3 * S, top + 3 * S),
        "#00A4DC")

    -- top bar: Back + title only
    local hb_h = math.floor(16 * S) * 2 + btn_h
    ev[#ev + 1] = shape(string.format("m 0 0 l %d 0 l %d %d l 0 %d", w, w, hb_h, hb_h), "#0F1216", "18")
    local back = { id = "exit", x0 = pad, y0 = 16 * S, x1 = pad + 170 * S, y1 = 16 * S + btn_h }
    local bhov = st.hover and inside(back, st.mx, st.my)
    ev[#ev + 1] = shape(rrect(back.x0, back.y0, back.x1, back.y1, 16 * S), bhov and "#343C48" or "#262C35")
    local bcy = (back.y0 + back.y1) / 2
    ev[#ev + 1] = shape(string.format("m %d %d l %d %d l %d %d", back.x0 + 30 * S, bcy, back.x0 + 46 * S,
        bcy - 11 * S, back.x0 + 46 * S, bcy + 11 * S), "#E8EAED")
    ev[#ev + 1] = text(back.x0 + 60 * S, bcy, 4, math.floor(21 * S), "#E8EAED", true, "Back")
    ev[#ev + 1] = text(back.x1 + 28 * S, bcy, 4, math.floor(24 * S), "#FFFFFF", true, esc(title))
    hit.head = hb_h

    -- time row
    local ty = top + pad
    ev[#ev + 1] = text(pad, ty, 7, math.floor(21 * S), "#E8EAED", true, dur and fmt(pos) or "Loading…")
    if dur then
        ev[#ev + 1] = text(w - pad, ty, 9, math.floor(21 * S), "#C9CED4", false, fmt(dur))
    end

    -- seek bar
    local sy = top + pad + 34 * S + 28 * S
    local sx0, sx1 = pad, w - pad
    local th = 14 * S
    local frac = 0
    if st.dragging and st.drag_frac then frac = st.drag_frac
    elseif dur and dur > 0 and pos then frac = math.max(0, math.min(1, pos / dur)) end
    local fx = sx0 + (sx1 - sx0) * frac
    ev[#ev + 1] = shape(rrect(sx0, sy - th / 2, sx1, sy + th / 2, th / 2), "#2C333D")
    if fx > sx0 + 2 then
        ev[#ev + 1] = shape(rrect(sx0, sy - th / 2, fx, sy + th / 2, th / 2), "#00A4DC")
    end
    local kr = 18 * S
    ev[#ev + 1] = shape(rrect(fx - kr, sy - kr, fx + kr, sy + kr, kr), "#FFFFFF")
    hit.seek = { x0 = sx0 - kr, x1 = sx1 + kr, y0 = sy - 26 * S, y1 = sy + 26 * S }

    -- buttons
    local defs = {
        { id = "back", label = "−10 s", w = 150 },
        { id = "pause", label = paused and "Play" or "Pause", icon = paused and "play" or "pause", w = 200,
            bg = "#00A4DC", fg = "#00141D", hov = "#33BDF0" },
        { id = "fwd", label = "+30 s", w = 150 },
        { id = "sub", label = "Subtitles: " .. track_label("sub"), w = 280 },
        { id = "audio", label = "Audio: " .. track_label("audio"), w = 260 },
        { id = "stop", label = "Stop", icon = "stop", w = 170, bg = "#B3261E", fg = "#FFFFFF", hov = "#D23A30" },
    }
    local gap = 12 * S
    local total = -gap
    for _, d in ipairs(defs) do total = total + d.w * S + gap end
    local bx = math.max(pad, (w - total) / 2)
    local by0 = h - pad - btn_h
    hit.buttons = {}
    for _, d in ipairs(defs) do
        local bw = d.w * S
        local r = { id = d.id, x0 = bx, y0 = by0, x1 = bx + bw, y1 = by0 + btn_h }
        local hov = st.hover and inside(r, st.mx, st.my)
        local bg = d.bg or "#262C35"
        if hov then bg = d.hov or "#343C48" end
        ev[#ev + 1] = shape(rrect(r.x0, r.y0, r.x1, r.y1, 16 * S), bg)
        local fg = d.fg or "#E8EAED"
        local cx, cy = (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2
        if d.icon then
            ev[#ev + 1] = icon(d.icon, cx - 34 * S, cy, S, fg)
            ev[#ev + 1] = text(cx - 14 * S, cy, 4, math.floor(21 * S), fg, true, esc(d.label))
        else
            ev[#ev + 1] = text(cx, cy, 5, math.floor(21 * S), fg, true, esc(d.label))
        end
        hit.buttons[#hit.buttons + 1] = r
        bx = bx + bw + gap
    end
    hit.top = top
    hit.buttons[#hit.buttons + 1] = back

    ov.data = table.concat(ev, "\n")
    ov:update()
end

-- ---------- input ----------

local function show()
    st.visible = true
    st.last_move = mp.get_time()
end

local function seek_to_x(x, exact)
    local dur = mp.get_property_number("duration")
    local r = hit.seek
    if not dur or not r then return end
    local x0, x1 = r.x0 + (r.y1 - r.y0) / 2 * 0.7, r.x1 - (r.y1 - r.y0) / 2 * 0.7
    local f = math.max(0, math.min(1, (x - x0) / (x1 - x0)))
    st.drag_frac = f
    mp.commandv("no-osd", "seek", f * dur, exact and "absolute+exact" or "absolute+keyframes")
end

local actions = {
    back = function() mp.commandv("no-osd", "seek", -10, "relative") end,
    fwd = function() mp.commandv("no-osd", "seek", 30, "relative") end,
    pause = function() mp.commandv("cycle", "pause") end,
    sub = function() mp.commandv("no-osd", "cycle", "sub") end,
    audio = function() mp.commandv("no-osd", "cycle", "audio") end,
    stop = function() mp.commandv("quit") end,
    exit = function() mp.commandv("quit") end,
}

mp.observe_property("mouse-pos", "native", function(_, m)
    if not m then return end
    local moved = m.x ~= st.mx or m.y ~= st.my
    st.mx, st.my, st.hover = m.x, m.y, m.hover
    if moved and m.hover then
        show()
        if st.dragging then seek_to_x(m.x, false) end
        render()
    end
end)

mp.add_forced_key_binding("MBTN_LEFT", "jellyxr-click", function(e)
    local m = mp.get_property_native("mouse-pos") or {}
    local x, y = m.x or st.mx, m.y or st.my
    if e.event == "down" then
        if not st.visible then
            show(); render(); return
        end
        if inside(hit.seek, x, y) then
            st.dragging = true
            seek_to_x(x, false)
            render()
            return
        end
        for _, b in ipairs(hit.buttons) do
            if inside(b, x, y) then
                actions[b.id]()
                show()
                mp.add_timeout(0.15, render)
                return
            end
        end
        if y < hit.top and y > hit.head then -- tap on the picture: hide the bars
            st.visible = false
            render()
        end
    elseif e.event == "up" then
        if st.dragging then
            st.dragging = false
            seek_to_x(x, true)
            st.drag_frac = nil
            render()
        end
    end
end, { complex = true })

-- No accidental fullscreen / context actions from double clicks or other buttons.
mp.add_forced_key_binding("MBTN_LEFT_DBL", "jellyxr-dbl", function() end)
mp.add_forced_key_binding("MBTN_RIGHT", "jellyxr-right", function() show(); render() end)

-- Bars disappear when the pointer leaves the window, or stops moving for 3 s
-- (unless it rests on one of the bars).
mp.add_periodic_timer(0.25, function()
    local idle = mp.get_time() - st.last_move
    local over = st.hover and (st.my >= hit.top or st.my <= hit.head)
    if st.visible and not st.dragging and mp.get_time() > st.hold_until then
        if (not st.hover and idle > 0.75) or (idle > HIDE_AFTER and not over) then
            st.visible = false
        end
    end
    render()
end)

mp.observe_property("pause", "bool", function() render() end)
mp.observe_property("osd-dimensions", "native", function() render() end)
-- Show the bars for a while: at start, and on request (script-message jellyxr-show <secs>).
local function hold(secs)
    show()
    st.hold_until = mp.get_time() + (tonumber(secs) or HIDE_AFTER)
    render()
end
mp.register_event("file-loaded", function() hold(HIDE_AFTER) end)
mp.register_script_message("jellyxr-show", hold)
