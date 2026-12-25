-- JellyXR player overlay for mpv.
-- Flat, translucent controls drawn over the video (top: Back + title, bottom:
-- seek bar, rewind / play-pause / forward, subtitle and audio pickers), operated
-- with the mouse / VR laser pointer only. Replaces mpv's OSC.

local mp = require "mp"
local utils = require "mp.utils"

local SCALE = tonumber(mp.get_opt("jellyxr-scale")) or 1.0
-- streaming qualities (bit/s, label); 0 = original file
local QUALITIES = {
    { 0, "Original" }, { 20000000, "20 Mbps · 1080p" }, { 10000000, "10 Mbps · 1080p" },
    { 6000000, "6 Mbps · 1080p" }, { 4000000, "4 Mbps · 720p" }, { 2000000, "2 Mbps · 720p" },
    { 1000000, "1 Mbps · 480p" },
}
local info = { source = 0, bitrate = tonumber(mp.get_opt("jellyxr-bitrate")) or 0, audio = {} }

local ov = mp.create_osd_overlay("ass-events")
local HIDE_AFTER = 3.0
local FONT = "Adwaita Sans"
local ACCENT = "#00A4DC"

local st = {
    visible = true,
    last_move = mp.get_time(),
    hold_until = 0,
    dragging = false,
    drag_frac = nil,
    mx = -1, my = -1, hover = false,
    menu = nil, -- nil | "audio" | "sub" | "quality"
}
local hit = {}
local upnext = nil -- { title = "S4 E8 · Name" } while the Up Next card is shown

-- ---------- helpers ----------

local function n(x) return math.floor(x + 0.5) end

local function col(hex) -- "#RRGGBB" -> ASS "&HBBGGRR&"
    return "&H" .. hex:sub(6, 7) .. hex:sub(4, 5) .. hex:sub(2, 3) .. "&"
end

local function alpha(opacity) -- 0..1 -> ASS alpha "&HAA&" (00 = opaque)
    return string.format("&H%02X&", n(255 * (1 - math.max(0, math.min(1, opacity)))))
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
        n(x0 + r), n(y0), n(x1 - r), n(y0), n(x1 - k), n(y0), n(x1), n(y0 + k), n(x1), n(y0 + r),
        n(x1), n(y1 - r), n(x1), n(y1 - k), n(x1 - k), n(y1), n(x1 - r), n(y1),
        n(x0 + r), n(y1), n(x0 + k), n(y1), n(x0), n(y1 - k), n(x0), n(y1 - r),
        n(x0), n(y0 + r), n(x0), n(y0 + k), n(x0 + k), n(y0), n(x0 + r), n(y0))
end

local function circle(cx, cy, r) return rrect(cx - r, cy - r, cx + r, cy + r, r) end

local function poly(pts)
    local s = string.format("m %d %d", n(pts[1][1]), n(pts[1][2]))
    for i = 2, #pts do s = s .. string.format(" l %d %d", n(pts[i][1]), n(pts[i][2])) end
    return s
end

-- filled ring segment from angle a0 to a1 (radians, screen coordinates)
local function arc(cx, cy, r_out, r_in, a0, a1)
    local pts, steps = {}, 24
    for i = 0, steps do
        local a = a0 + (a1 - a0) * i / steps
        pts[#pts + 1] = { cx + r_out * math.cos(a), cy + r_out * math.sin(a) }
    end
    for i = steps, 0, -1 do
        local a = a0 + (a1 - a0) * i / steps
        pts[#pts + 1] = { cx + r_in * math.cos(a), cy + r_in * math.sin(a) }
    end
    return poly(pts)
end

local function fill(path, color, opacity)
    return string.format("{\\an7\\pos(0,0)\\bord0\\shad0\\1c%s\\1a%s\\p1}%s{\\p0}",
        col(color), alpha(opacity or 1), path)
end

local function outline(path, color, width, opacity)
    return string.format("{\\an7\\pos(0,0)\\bord%.1f\\shad0\\1a&HFF&\\3c%s\\3a%s\\p1}%s{\\p0}",
        width, col(color), alpha(opacity or 1), path)
end

local function text(x, y, an, size, color, bold, s, opacity)
    return string.format("{\\an%d\\pos(%d,%d)\\fn%s\\fs%d\\b%d\\bord0\\shad0\\1c%s\\1a%s}%s",
        an, n(x), n(y), FONT, n(size), bold and 1 or 0, col(color), alpha(opacity or 1), s)
end

local function inside(r, x, y)
    return r and x >= r.x0 and x <= r.x1 and y >= r.y0 and y <= r.y1
end

local function hovered(r) return st.hover and inside(r, st.mx, st.my) end

-- vertical gradient: opacity goes from o0 at y0 to o1 at y1
local function gradient(ev, w, y0, y1, o0, o1)
    -- bands share exact integer edges, so there are no overlapping (darker) lines
    local steps = 48
    for i = 0, steps - 1 do
        local a, b = n(y0 + (y1 - y0) * i / steps), n(y0 + (y1 - y0) * (i + 1) / steps)
        if a ~= b then
            local t = (i + 0.5) / steps
            local o = o0 + (o1 - o0) * (t * t * (3 - 2 * t)) -- smoothstep
            local lo, hi = math.min(a, b), math.max(a, b)
            ev[#ev + 1] = fill(string.format("m 0 %d l %d %d l %d %d l 0 %d", lo, n(w), lo, n(w), hi, hi),
                "#000000", o)
        end
    end
end

-- ---------- tracks ----------

local LANG = {
    eng = "English", spa = "Spanish", fre = "French", fra = "French", ger = "German", deu = "German",
    ita = "Italian", por = "Portuguese", jpn = "Japanese", chi = "Chinese", zho = "Chinese",
    kor = "Korean", rus = "Russian", dut = "Dutch", nld = "Dutch", swe = "Swedish", nor = "Norwegian",
    dan = "Danish", fin = "Finnish", pol = "Polish", tur = "Turkish", ara = "Arabic", hin = "Hindi",
    gre = "Greek", ell = "Greek", heb = "Hebrew", hun = "Hungarian", cze = "Czech", ces = "Czech",
    tha = "Thai", vie = "Vietnamese", ind = "Indonesian", ukr = "Ukrainian", und = "Unknown",
    en = "English", es = "Spanish", fr = "French", de = "German", it = "Italian", pt = "Portuguese",
    ja = "Japanese", zh = "Chinese", ko = "Korean", ru = "Russian", nl = "Dutch", sv = "Swedish",
    no = "Norwegian", nb = "Norwegian", da = "Danish", fi = "Finnish", pl = "Polish", tr = "Turkish",
    ar = "Arabic", hi = "Hindi", el = "Greek", he = "Hebrew", hu = "Hungarian", cs = "Czech",
    th = "Thai", vi = "Vietnamese", id = "Indonesian", uk = "Ukrainian",
}

local CODEC = {
    eac3 = "Dolby Digital+", ac3 = "Dolby Digital", truehd = "Dolby TrueHD", dts = "DTS",
    aac = "AAC", flac = "FLAC", opus = "Opus", mp3 = "MP3", vorbis = "Vorbis", pcm_s16le = "PCM",
    subrip = "SRT", ass = "ASS", ssa = "SSA", webvtt = "WebVTT", mov_text = "Text",
    hdmv_pgs_subtitle = "PGS", dvd_subtitle = "VobSub", dvb_subtitle = "DVB",
}

local function lang_name(code)
    if not code or code == "" then return nil end
    local base = code:lower():match("^([a-z]+)") or code
    return LANG[base] or code
end

local function channels(c)
    if not c then return nil end
    if c == 1 then return "Mono" elseif c == 2 then return "Stereo" elseif c == 6 then return "5.1"
    elseif c == 8 then return "7.1" end
    return c .. " ch"
end

local function mbps(b) return string.format(b >= 10000000 and "%.0f Mbps" or "%.1f Mbps", b / 1e6) end

local function track_items(kind)
    local items = {}
    if kind == "quality" then
        for _, q in ipairs(QUALITIES) do
            if q[1] == 0 or info.source == 0 or q[1] < info.source then
                local label = q[2]
                if q[1] == 0 and info.source > 0 then label = "Original · " .. mbps(info.source) end
                items[#items + 1] = { id = q[1], label = label, selected = q[1] == info.bitrate }
            end
        end
        return items
    end
    if kind == "audio" and info.bitrate > 0 and #info.audio > 1 then
        -- transcoding: the server sends one audio track; offer the file's tracks instead
        for _, a in ipairs(info.audio) do
            local label = a.label
            if #label > 48 then label = label:sub(1, 46) .. "…" end
            items[#items + 1] = { id = a.index, label = label, selected = a.selected, server = true }
        end
        return items
    end
    if kind == "sub" then items[1] = { id = "no", label = "Off" } end
    for _, t in ipairs(mp.get_property_native("track-list") or {}) do
        if t.type == kind then
            local parts = {}
            local lang = lang_name(t.lang)
            if lang then parts[#parts + 1] = lang end
            if t.title and t.title ~= "" and t.title ~= lang then parts[#parts + 1] = t.title end
            if t.codec then parts[#parts + 1] = CODEC[t.codec] or t.codec:upper() end
            if kind == "audio" then parts[#parts + 1] = channels(t["demux-channel-count"]) end
            if t.forced then parts[#parts + 1] = "Forced" end
            if t["hearing-impaired"] and not (t.title or ""):find("SDH") then parts[#parts + 1] = "SDH" end
            if #parts == 0 then parts[1] = "Track " .. t.id end
            local label = table.concat(parts, " · ")
            if #label > 48 then label = label:sub(1, 46) .. "…" end
            items[#items + 1] = { id = t.id, label = label, selected = t.selected }
        end
    end
    if kind == "sub" then
        local any = false
        for i = 2, #items do any = any or items[i].selected end
        items[1].selected = not any
    end
    return items
end

-- ---------- icons ----------

local function icon_play(ev, cx, cy, s, c)
    ev[#ev + 1] = fill(poly({ { cx - 11 * s, cy - 17 * s }, { cx + 17 * s, cy }, { cx - 11 * s, cy + 17 * s } }), c)
end

local function icon_pause(ev, cx, cy, s, c)
    ev[#ev + 1] = fill(rrect(cx - 13 * s, cy - 17 * s, cx - 4 * s, cy + 17 * s, 2.5 * s), c)
    ev[#ev + 1] = fill(rrect(cx + 4 * s, cy - 17 * s, cx + 13 * s, cy + 17 * s, 2.5 * s), c)
end

-- circular arrow with a number in it; dir = -1 rewind, +1 forward
local function icon_skip(ev, cx, cy, s, c, label, dir)
    local r, th = 19 * s, 3.2 * s
    local top = -math.pi / 2
    if dir < 0 then
        ev[#ev + 1] = fill(arc(cx, cy, r + th / 2, r - th / 2, top + 0.35, top + 2 * math.pi - 0.35), c)
        local ax, ay = cx + r * math.cos(top + 0.35), cy + r * math.sin(top + 0.35)
        ev[#ev + 1] = fill(poly({ { ax - 9 * s, ay }, { ax + 2 * s, ay - 8 * s }, { ax + 2 * s, ay + 8 * s } }), c)
    else
        ev[#ev + 1] = fill(arc(cx, cy, r + th / 2, r - th / 2, top - 2 * math.pi + 0.35, top - 0.35), c)
        local ax, ay = cx + r * math.cos(top - 0.35), cy + r * math.sin(top - 0.35)
        ev[#ev + 1] = fill(poly({ { ax + 9 * s, ay }, { ax - 2 * s, ay - 8 * s }, { ax - 2 * s, ay + 8 * s } }), c)
    end
    ev[#ev + 1] = text(cx, cy + 1 * s, 5, 15 * s, c, true, label)
end

local function icon_subs(ev, cx, cy, s, c)
    ev[#ev + 1] = outline(rrect(cx - 17 * s, cy - 13 * s, cx + 17 * s, cy + 13 * s, 5 * s), c, 2.6 * s)
    ev[#ev + 1] = fill(rrect(cx - 10 * s, cy + 1 * s, cx + 3 * s, cy + 5 * s, 2 * s), c)
    ev[#ev + 1] = fill(rrect(cx + 6 * s, cy + 1 * s, cx + 10 * s, cy + 5 * s, 2 * s), c)
    ev[#ev + 1] = fill(rrect(cx - 10 * s, cy - 6 * s, cx - 6 * s, cy - 2 * s, 2 * s), c)
    ev[#ev + 1] = fill(rrect(cx - 3 * s, cy - 6 * s, cx + 10 * s, cy - 2 * s, 2 * s), c)
end

local function icon_audio(ev, cx, cy, s, c)
    local x = cx - 8 * s
    ev[#ev + 1] = fill(poly({ { x - 10 * s, cy - 6 * s }, { x - 3 * s, cy - 6 * s }, { x + 6 * s, cy - 14 * s },
        { x + 6 * s, cy + 14 * s }, { x - 3 * s, cy + 6 * s }, { x - 10 * s, cy + 6 * s } }), c)
    ev[#ev + 1] = fill(arc(x + 6 * s, cy, 10 * s, 7.2 * s, -0.75, 0.75), c)
    ev[#ev + 1] = fill(arc(x + 6 * s, cy, 17 * s, 14.2 * s, -0.8, 0.8), c)
end

local function icon_quality(ev, cx, cy, s, c)
    -- gear: thick ring plus 8 teeth, open centre
    ev[#ev + 1] = fill(arc(cx, cy, 13 * s, 6.5 * s, 0, 2 * math.pi), c)
    for i = 0, 7 do
        local a = i * math.pi / 4
        local ca, sa = math.cos(a), math.sin(a)
        local function pt(r, t) return { cx + r * ca - t * sa, cy + r * sa + t * ca } end
        ev[#ev + 1] = fill(poly({ pt(11 * s, -3.6 * s), pt(18 * s, -2.8 * s), pt(18 * s, 2.8 * s), pt(11 * s, 3.6 * s) }), c)
    end
end

local function icon_back(ev, x, cy, s, c)
    ev[#ev + 1] = fill(poly({ { x + 10 * s, cy - 11 * s }, { x + 13.5 * s, cy - 7.5 * s }, { x + 6 * s, cy },
        { x + 13.5 * s, cy + 7.5 * s }, { x + 10 * s, cy + 11 * s }, { x - 1 * s, cy } }), c)
end

-- ---------- drawing ----------

-- Up Next card: bottom right, above the controls when they are shown.
local function draw_upnext(ev, w, h, S, bars)
    if not upnext or st.menu then return end
    local white = "#FFFFFF"
    local cw, ch = 460 * S, 172 * S
    local x1 = w - 32 * S
    local y1 = bars and (h - 214 * S) or (h - 40 * S)
    local x0, y0 = x1 - cw, y1 - ch
    ev[#ev + 1] = fill(rrect(x0, y0, x1, y1, 18 * S), "#101418", 0.9)
    local pos = mp.get_property_number("time-pos") or 0
    local dur = mp.get_property_number("duration") or 0
    local left = math.max(0, math.ceil((upnext.deadline or dur) - pos))
    ev[#ev + 1] = text(x0 + 26 * S, y0 + 34 * S, 4, 16 * S, ACCENT, true, "UP NEXT")
    local t = upnext.title
    if #t > 40 then t = t:sub(1, 38) .. "…" end
    ev[#ev + 1] = text(x0 + 26 * S, y0 + 70 * S, 4, 23 * S, white, true, esc(t))
    -- countdown bar
    local frac = math.max(0, math.min(1, 1 - left / math.max(1, upnext.lead)))
    ev[#ev + 1] = fill(rrect(x0 + 26 * S, y0 + 98 * S, x1 - 26 * S, y0 + 102 * S, 2 * S), white, 0.2)
    ev[#ev + 1] = fill(rrect(x0 + 26 * S, y0 + 98 * S, x0 + 26 * S + (cw - 52 * S) * frac, y0 + 102 * S, 2 * S), ACCENT)
    local by = y0 + 136 * S
    local play = { x0 = x0 + 22 * S, y0 = by - 24 * S, x1 = x0 + 250 * S, y1 = by + 24 * S }
    ev[#ev + 1] = fill(rrect(play.x0, play.y0, play.x1, play.y1, 24 * S), ACCENT, hovered(play) and 1 or 0.9)
    ev[#ev + 1] = text((play.x0 + play.x1) / 2, by, 5, 19 * S, white, true,
        left > 0 and string.format("Play now · %ds", left) or "Playing…")
    local cancel = { x0 = play.x1 + 14 * S, y0 = by - 24 * S, x1 = x1 - 22 * S, y1 = by + 24 * S }
    if hovered(cancel) then ev[#ev + 1] = fill(rrect(cancel.x0, cancel.y0, cancel.x1, cancel.y1, 24 * S), white, 0.12) end
    ev[#ev + 1] = text((cancel.x0 + cancel.x1) / 2, by, 5, 19 * S, white, true, "Cancel", 0.9)
    hit.up_play, hit.up_cancel, hit.up_box = play, cancel, { x0 = x0, y0 = y0, x1 = x1, y1 = y1 }
end

local function render()
    local w, h = mp.get_osd_size()
    if not w or w <= 0 or h <= 0 then return end
    ov.res_x, ov.res_y = w, h
    hit = { buttons = {}, menu = {}, seek = nil, top = math.huge, head = -1 }
    local S = math.max(0.25, math.min(4, h / 760 * SCALE))
    if not st.visible then
        local ev = {}
        draw_upnext(ev, w, h, S, false)
        ov.data = table.concat(ev, "\n")
        ov:update()
        return
    end

    local pad = 32 * S
    local ev = {}
    local pos = mp.get_property_number("time-pos")
    local dur = mp.get_property_number("duration")
    local paused = mp.get_property_bool("pause")
    local title = mp.get_property("media-title") or ""
    if #title > 90 then title = title:sub(1, 88) .. "…" end
    local white = "#FFFFFF"

    local function button(id, cx, cy, r, draw)
        local b = { id = id, x0 = cx - r, y0 = cy - r, x1 = cx + r, y1 = cy + r }
        local hov = hovered(b) or st.menu == id
        if hov then ev[#ev + 1] = fill(circle(cx, cy, r), white, 0.16) end
        draw(hov and 1 or 0.88)
        hit.buttons[#hit.buttons + 1] = b
        return b
    end

    -- top: gradient, Back, title
    local head_h = 150 * S
    gradient(ev, w, 0, head_h, 0.62, 0)
    local by = 52 * S
    local back = { id = "exit", x0 = pad - 14 * S, y0 = by - 28 * S, x1 = pad + 118 * S, y1 = by + 28 * S }
    local bh = hovered(back)
    if bh then ev[#ev + 1] = fill(rrect(back.x0, back.y0, back.x1, back.y1, 28 * S), white, 0.16) end
    icon_back(ev, pad, by, S, white)
    ev[#ev + 1] = text(pad + 26 * S, by, 4, 23 * S, white, true, "Back", bh and 1 or 0.9)
    hit.buttons[#hit.buttons + 1] = back
    ev[#ev + 1] = text(back.x1 + 28 * S, by, 4, 25 * S, white, true, esc(title))
    hit.head = by + 34 * S

    -- bottom: gradient, times, seek bar, controls
    local foot_h = 270 * S
    gradient(ev, w, h, h - foot_h, 0.78, 0)
    local cy = h - 62 * S          -- controls row
    local sy = h - 136 * S         -- seek bar
    local ty = sy - 30 * S         -- time labels
    ev[#ev + 1] = text(pad, ty, 1, 21 * S, white, true, dur and fmt(pos) or "Loading…")
    if dur then ev[#ev + 1] = text(w - pad, ty, 3, 21 * S, white, false, fmt(dur), 0.75) end

    local sx0, sx1 = pad, w - pad
    hit.seek = { x0 = sx0 - 12 * S, x1 = sx1 + 12 * S, y0 = sy - 22 * S, y1 = sy + 22 * S }
    local seek_hot = st.dragging or hovered(hit.seek)
    local th = (seek_hot and 8 or 5) * S
    local frac = 0
    if st.dragging and st.drag_frac then frac = st.drag_frac
    elseif dur and dur > 0 and pos then frac = math.max(0, math.min(1, pos / dur)) end
    local fx = sx0 + (sx1 - sx0) * frac
    ev[#ev + 1] = fill(rrect(sx0, sy - th / 2, sx1, sy + th / 2, th / 2), white, 0.28)
    local cache = mp.get_property_number("demuxer-cache-time")
    if cache and dur and dur > 0 and pos then
        local cx1 = sx0 + (sx1 - sx0) * math.max(0, math.min(1, cache / dur))
        if cx1 > fx then ev[#ev + 1] = fill(rrect(fx, sy - th / 2, cx1, sy + th / 2, th / 2), white, 0.28) end
    end
    if fx > sx0 + 1 then ev[#ev + 1] = fill(rrect(sx0, sy - th / 2, fx, sy + th / 2, th / 2), ACCENT) end
    local kr = (seek_hot and 12 or 8) * S
    ev[#ev + 1] = fill(circle(fx, sy, kr), white)

    local mid = w / 2
    button("rew", mid - 120 * S, cy, 34 * S, function(o) icon_skip(ev, mid - 120 * S, cy, S, white, "10", -1) end)
    button("play", mid, cy, 42 * S, function(o)
        if paused then icon_play(ev, mid + 3 * S, cy, S * 1.15, white) else icon_pause(ev, mid, cy, S * 1.05, white) end
    end)
    button("fwd", mid + 120 * S, cy, 34 * S, function(o) icon_skip(ev, mid + 120 * S, cy, S, white, "30", 1) end)
    local ax = w - pad - 26 * S
    local sx = ax - 84 * S
    local qx = sx - 84 * S
    button("quality", qx, cy, 30 * S, function(o) icon_quality(ev, qx, cy, S, white) end)
    if info.bitrate > 0 then
        ev[#ev + 1] = text(qx, cy + 34 * S, 8, 13 * S, ACCENT, true, mbps(info.bitrate):gsub(" Mbps", "M"))
    end
    button("sub", sx, cy, 30 * S, function(o) icon_subs(ev, sx, cy, S, white) end)
    button("audio", ax, cy, 30 * S, function(o) icon_audio(ev, ax, cy, S, white) end)
    hit.top = ty - 30 * S

    -- track picker
    if st.menu then
        local items = track_items(st.menu)
        local row = 54 * S
        local mw = 420 * S
        local mx1 = w - pad + 10 * S
        local mx0 = mx1 - mw
        local my1 = cy - 46 * S
        local heading = 48 * S
        local my0 = my1 - heading - row * #items - 12 * S
        ev[#ev + 1] = fill(rrect(mx0, my0, mx1, my1, 18 * S), "#101418", 0.88)
        ev[#ev + 1] = text(mx0 + 24 * S, my0 + heading / 2 + 6 * S, 4, 18 * S, white,
            true, ({ audio = "AUDIO", sub = "SUBTITLES", quality = "QUALITY" })[st.menu], 0.6)
        local y = my0 + heading
        for _, it in ipairs(items) do
            local r = { id = "pick", track = it.id, server = it.server, x0 = mx0 + 8 * S, y0 = y, x1 = mx1 - 8 * S, y1 = y + row }
            if hovered(r) then ev[#ev + 1] = fill(rrect(r.x0, r.y0, r.x1, r.y1, 12 * S), white, 0.12) end
            if it.selected then
                local kx, ky = r.x0 + 22 * S, y + row / 2
                ev[#ev + 1] = fill(poly({ { kx - 8 * S, ky }, { kx - 5 * S, ky - 3 * S }, { kx - 1 * S, ky + 1 * S },
                    { kx + 8 * S, ky - 8 * S }, { kx + 11 * S, ky - 5 * S }, { kx - 1 * S, ky + 7 * S } }), ACCENT)
            end
            ev[#ev + 1] = text(r.x0 + 44 * S, y + row / 2, 4, 20 * S, white, it.selected, esc(it.label),
                it.selected and 1 or 0.85)
            hit.menu[#hit.menu + 1] = r
            y = y + row
        end
        hit.menu_box = { x0 = mx0, y0 = my0, x1 = mx1, y1 = my1 }
    end

    draw_upnext(ev, w, h, S, true)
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
    local x0, x1 = r.x0 + 12, r.x1 - 12
    local f = math.max(0, math.min(1, (x - x0) / (x1 - x0)))
    st.drag_frac = f
    mp.commandv("no-osd", "seek", f * dur, exact and "absolute+exact" or "absolute+keyframes")
end

local actions = {
    rew = function() mp.commandv("no-osd", "seek", -10, "relative") end,
    fwd = function() mp.commandv("no-osd", "seek", 30, "relative") end,
    play = function() mp.commandv("cycle", "pause") end,
    sub = function() st.menu = (st.menu ~= "sub") and "sub" or nil end,
    audio = function() st.menu = (st.menu ~= "audio") and "audio" or nil end,
    quality = function() st.menu = (st.menu ~= "quality") and "quality" or nil end,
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
        if upnext and inside(hit.up_play, x, y) then
            mp.commandv("script-message", "jellyxr-next")
            upnext.title = "Loading…"
            render()
            return
        elseif upnext and inside(hit.up_cancel, x, y) then
            mp.commandv("script-message", "jellyxr-upnext-cancel")
            upnext = nil
            render()
            return
        elseif upnext and inside(hit.up_box, x, y) then
            return
        end
        if not st.visible then
            show(); render(); return
        end
        if st.menu then
            for _, r in ipairs(hit.menu or {}) do
                if inside(r, x, y) then
                    if st.menu == "quality" then
                        info.bitrate = r.track
                        mp.commandv("script-message", "jellyxr-quality", tostring(r.track))
                    elseif r.server then
                        for _, a in ipairs(info.audio) do a.selected = a.index == r.track end
                        mp.commandv("script-message", "jellyxr-audio", tostring(r.track))
                    else
                        mp.set_property(st.menu == "audio" and "aid" or "sid", tostring(r.track))
                    end
                    st.menu = nil
                    show()
                    mp.add_timeout(0.15, render)
                    return
                end
            end
            if not inside(hit.menu_box, x, y) then
                local on_toggle = false
                for _, b in ipairs(hit.buttons) do
                    if (b.id == "sub" or b.id == "audio" or b.id == "quality") and inside(b, x, y) then
                        on_toggle = true
                    end
                end
                if not on_toggle then
                    st.menu = nil; show(); render(); return
                end
            else
                return
            end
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
                render()
                mp.add_timeout(0.15, render)
                return
            end
        end
        if y < hit.top and y > hit.head then -- tap on the picture: hide the controls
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

-- Controls disappear when the pointer leaves the window, or stops moving for 3 s
-- (unless it rests on the controls or a track list is open).
mp.add_periodic_timer(0.25, function()
    local idle = mp.get_time() - st.last_move
    local over = st.hover and (st.my >= hit.top or st.my <= hit.head)
    if st.visible and not st.dragging and not st.menu and mp.get_time() > st.hold_until then
        if (not st.hover and idle > 0.75) or (idle > HIDE_AFTER and not over) then
            st.visible = false
        end
    end
    if st.menu and not st.hover and idle > HIDE_AFTER * 2 then
        st.menu = nil
        st.visible = false
    end
    render()
end)

-- Show the controls for a while: at start, and on request (script-message jellyxr-show <secs> [menu]).
local function hold(secs, menu)
    show()
    st.hold_until = mp.get_time() + (tonumber(secs) or HIDE_AFTER)
    if menu == "audio" or menu == "sub" or menu == "quality" then st.menu = menu end
    render()
end
mp.observe_property("pause", "bool", function() render() end)
mp.observe_property("osd-dimensions", "native", function() render() end)
mp.register_event("file-loaded", function() hold(HIDE_AFTER) end)
mp.register_script_message("jellyxr-show", hold)

-- From JellyXR: source bitrate, current bitrate, server audio streams (JSON).
mp.register_script_message("jellyxr-info", function(source, bitrate, audio)
    info.source = tonumber(source) or 0
    info.bitrate = tonumber(bitrate) or 0
    info.audio = (audio and utils.parse_json(audio)) or {}
    render()
end)

-- From JellyXR: show / hide the Up Next card.
mp.register_script_message("jellyxr-upnext", function(title, deadline)
    local pos = mp.get_property_number("time-pos") or 0
    local dur = mp.get_property_number("duration") or 0
    local d = tonumber(deadline) or dur
    upnext = { title = title or "", deadline = d, lead = math.max(1, d - pos) }
    render()
end)
mp.register_script_message("jellyxr-upnext-hide", function()
    upnext = nil
    render()
end)
