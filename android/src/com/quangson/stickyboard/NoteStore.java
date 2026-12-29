package com.quangson.stickyboard;

import android.graphics.Color;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Shared data model & exact Per-Note LWW merge algorithm matching PC/Laptop StickyBoard-Lite (Rust).
 */
public final class NoteStore {

    public static final class ColorPreset {
        public final String nameVi;
        public final String nameEn;
        public final int rgb; // 0x00RRGGBB

        public ColorPreset(String nameVi, String nameEn, int rgb) {
            this.nameVi = nameVi;
            this.nameEn = nameEn;
            this.rgb = rgb;
        }
    }

    public static final ColorPreset[] PRESETS = new ColorPreset[]{
        new ColorPreset("Vàng nắng", "Butter Yellow", 0xFFF4B8),
        new ColorPreset("Xanh bạc hà", "Mint Green", 0xD2F5D8),
        new ColorPreset("Xanh trời", "Sky Blue", 0xCDE8FF),
        new ColorPreset("Hồng phấn", "Rose Pink", 0xFFD6E5),
        new ColorPreset("Tím oải hương", "Lavender", 0xE6DAFF),
        new ColorPreset("Cam đào", "Soft Peach", 0xFFE2C6),
        new ColorPreset("Trắng tinh", "Clean White", 0xF8FAFC),
        new ColorPreset("Xám ghi", "Cool Slate", 0xDDE4EC),
        new ColorPreset("Tối đêm", "Midnight Dark", 0x263244),
        new ColorPreset("Xanh rừng tối", "Forest Dark", 0x1F3A33)
    };

    public static final class Note {
        public String id;
        public String title;
        public String body;
        public int colorRgb; // 0x00RRGGBB
        public boolean pinned;
        public boolean collapsed;
        public boolean poppedOut;
        public long updatedAtMs;
        public boolean deleted;
        public boolean syncEnabled = true;

        public JSONObject toJson() throws Exception {
            JSONObject o = new JSONObject();
            o.put("id", id);
            o.put("title", title == null ? "" : title);
            o.put("body", body == null ? "" : body);
            o.put("color_rgb", colorRgb & 0xFFFFFF);
            o.put("pinned", pinned);
            o.put("collapsed", collapsed);
            o.put("popped_out", poppedOut);
            JSONObject pop = new JSONObject();
            pop.put("x", 160);
            pop.put("y", 120);
            pop.put("w", 320);
            pop.put("h", 280);
            o.put("popout", pop);
            o.put("updated_at_ms", updatedAtMs);
            o.put("deleted", deleted);
            o.put("sync_enabled", syncEnabled);
            return o;
        }

        public static Note fromJson(JSONObject o) {
            Note n = new Note();
            n.id = o.optString("id", "android-" + System.currentTimeMillis());
            n.title = o.optString("title", "");
            n.body = o.optString("body", "");
            n.colorRgb = o.optInt("color_rgb", 0xFFF4B8) & 0xFFFFFF;
            n.pinned = o.optBoolean("pinned", false);
            n.collapsed = o.optBoolean("collapsed", false);
            n.poppedOut = o.optBoolean("popped_out", false);
            n.updatedAtMs = o.optLong("updated_at_ms", 0L);
            n.deleted = o.optBoolean("deleted", false);
            n.syncEnabled = o.optBoolean("sync_enabled", true);
            return n;
        }
    }

    public static boolean isDark(int rgb) {
        int r = (rgb >> 16) & 0xFF;
        int g = (rgb >> 8) & 0xFF;
        int b = rgb & 0xFF;
        int lum = (2126 * r + 7152 * g + 722 * b) / 10000;
        return lum < 135;
    }

    public static int argb(int rgb) {
        return 0xFF000000 | (rgb & 0xFFFFFF);
    }

    public static int textColor(int rgb) {
        return isDark(rgb) ? 0xFFF3F6FA : 0xFF1B2430;
    }

    public static int mutedColor(int rgb) {
        return isDark(rgb) ? 0xFFB6C4D8 : 0xFF4B596B;
    }

    public static int headerColor(int rgb) {
        int r = (rgb >> 16) & 0xFF;
        int g = (rgb >> 8) & 0xFF;
        int b = rgb & 0xFF;
        if (isDark(rgb)) {
            return Color.rgb(Math.min(255, r + 18), Math.min(255, g + 18), Math.min(255, b + 20));
        } else {
            return Color.rgb((r * 91) / 100, (g * 91) / 100, (b * 91) / 100);
        }
    }

    public static int borderColor(int rgb, boolean pinned) {
        if (pinned) {
            return isDark(rgb) ? 0xFFF5B942 : 0xFFD97706;
        }
        int r = (rgb >> 16) & 0xFF;
        int g = (rgb >> 8) & 0xFF;
        int b = rgb & 0xFF;
        if (isDark(rgb)) {
            return Color.rgb(Math.min(255, r + 38), Math.min(255, g + 38), Math.min(255, b + 42));
        } else {
            return Color.rgb((r * 78) / 100, (g * 78) / 100, (b * 78) / 100);
        }
    }

    public static void sortNotes(List<Note> list) {
        Collections.sort(list, new Comparator<Note>() {
            @Override
            public int compare(Note a, Note b) {
                if (a.deleted != b.deleted) return a.deleted ? 1 : -1;
                if (a.pinned != b.pinned) return b.pinned ? 1 : -1;
                int cmp = Long.compare(b.updatedAtMs, a.updatedAtMs);
                if (cmp != 0) return cmp;
                return b.id.compareTo(a.id);
            }
        });
    }

    public static boolean mergeRemote(List<Note> local, List<Note> remote) {
        Map<String, Note> map = new HashMap<>();
        for (Note n : local) {
            map.put(n.id, n);
        }
        boolean changed = false;
        for (Note r : remote) {
            if (!r.syncEnabled) continue;
            Note cur = map.get(r.id);
            if (cur == null) {
                r.syncEnabled = true;
                map.put(r.id, r);
                changed = true;
            } else {
                // Preserve local-only notes if user turned off sync on this phone
                if (!cur.syncEnabled) continue;
                boolean remoteWins = (r.updatedAtMs > cur.updatedAtMs)
                    || (r.updatedAtMs == cur.updatedAtMs && r.deleted && !cur.deleted);
                if (remoteWins) {
                    r.syncEnabled = true;
                    map.put(r.id, r);
                    changed = true;
                }
            }
        }
        if (changed) {
            local.clear();
            local.addAll(map.values());
            sortNotes(local);
        }
        return changed;
    }

    public static List<Note> load(File file) {
        List<Note> out = new ArrayList<>();
        if (!file.exists()) return out;
        try (FileInputStream fis = new FileInputStream(file)) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while ((n = fis.read(buf)) > 0) {
                bos.write(buf, 0, n);
            }
            JSONArray arr = new JSONArray(new String(bos.toByteArray(), StandardCharsets.UTF_8));
            for (int i = 0; i < arr.length(); i++) {
                out.add(Note.fromJson(arr.getJSONObject(i)));
            }
            sortNotes(out);
        } catch (Exception ignored) {
        }
        return out;
    }

    public static void save(File file, List<Note> notes) {
        try {
            JSONArray arr = new JSONArray();
            for (Note n : notes) {
                arr.put(n.toJson());
            }
            File tmp = new File(file.getParentFile(), "notes.json.tmp");
            try (FileOutputStream fos = new FileOutputStream(tmp)) {
                fos.write(arr.toString(2).getBytes(StandardCharsets.UTF_8));
            }
            if (!tmp.renameTo(file)) {
                try (FileOutputStream fos = new FileOutputStream(file)) {
                    fos.write(arr.toString(2).getBytes(StandardCharsets.UTF_8));
                }
                //noinspection ResultOfMethodCallIgnored
                tmp.delete();
            }
        } catch (Exception ignored) {
        }
    }
}
