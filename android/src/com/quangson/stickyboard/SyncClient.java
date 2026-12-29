package com.quangson.stickyboard;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * Pure Android HttpURLConnection client syncing against StickyBoard-Lite Server
 * over LAN (10.20.30.6:18420) with automatic Tailscale (100.72.95.4:18420) failover.
 */
public final class SyncClient {

    public static final class SyncResult {
        public final boolean ok;
        public final String endpoint;
        public final String error;
        public final List<NoteStore.Note> remoteNotes;

        public SyncResult(boolean ok, String endpoint, String error, List<NoteStore.Note> remoteNotes) {
            this.ok = ok;
            this.endpoint = endpoint;
            this.error = error;
            this.remoteNotes = remoteNotes;
        }
    }

    public static SyncResult sync(List<String> urls, String token, String deviceId, List<NoteStore.Note> localNotes) {
        if (urls == null || urls.isEmpty()) {
            return new SyncResult(false, "", "No server URLs configured", null);
        }
        String payload;
        try {
            JSONObject req = new JSONObject();
            req.put("device_id", deviceId);
            JSONArray arr = new JSONArray();
            for (NoteStore.Note n : localNotes) {
                if (n.syncEnabled) {
                    arr.put(n.toJson());
                }
            }
            req.put("notes", arr);
            payload = req.toString();
        } catch (Exception e) {
            return new SyncResult(false, "", "JSON error: " + e.getMessage(), null);
        }

        String lastErr = "unreachable";
        for (String raw : urls) {
            String base = raw == null ? "" : raw.trim();
            while (base.endsWith("/")) base = base.substring(0, base.length() - 1);
            if (base.isEmpty()) continue;

            HttpURLConnection conn = null;
            try {
                URL u = new URL(base + "/api/v1/sync");
                conn = (HttpURLConnection) u.openConnection();
                conn.setRequestMethod("POST");
                conn.setConnectTimeout(2200);
                conn.setReadTimeout(5000);
                conn.setDoOutput(true);
                conn.setRequestProperty("Content-Type", "application/json; charset=utf-8");
                if (token != null && !token.isEmpty()) {
                    conn.setRequestProperty("X-Sync-Token", token);
                }

                byte[] bodyBytes = payload.getBytes(StandardCharsets.UTF_8);
                conn.setFixedLengthStreamingMode(bodyBytes.length);
                try (OutputStream os = conn.getOutputStream()) {
                    os.write(bodyBytes);
                }

                int code = conn.getResponseCode();
                if (code == 200) {
                    String respText = readStream(conn.getInputStream());
                    JSONObject obj = new JSONObject(respText);
                    if (obj.optBoolean("ok", false)) {
                        JSONArray rArr = obj.optJSONArray("notes");
                        List<NoteStore.Note> remote = new ArrayList<>();
                        if (rArr != null) {
                            for (int i = 0; i < rArr.length(); i++) {
                                remote.add(NoteStore.Note.fromJson(rArr.getJSONObject(i)));
                            }
                        }
                        return new SyncResult(true, base, null, remote);
                    }
                    lastErr = base + " (bad response)";
                } else {
                    lastErr = base + " (HTTP " + code + ")";
                }
            } catch (Exception e) {
                lastErr = base + " (" + e.getClass().getSimpleName() + ")";
            } finally {
                if (conn != null) conn.disconnect();
            }
        }
        return new SyncResult(false, "", lastErr, null);
    }

    public static String checkHealth(List<String> urls) {
        StringBuilder sb = new StringBuilder();
        for (String raw : urls) {
            String base = raw == null ? "" : raw.trim();
            while (base.endsWith("/")) base = base.substring(0, base.length() - 1);
            if (base.isEmpty()) continue;
            HttpURLConnection conn = null;
            try {
                URL u = new URL(base + "/health");
                conn = (HttpURLConnection) u.openConnection();
                conn.setRequestMethod("GET");
                conn.setConnectTimeout(2000);
                conn.setReadTimeout(3000);
                int code = conn.getResponseCode();
                if (code == 200) {
                    sb.append("✓ ").append(base).append(" → OK\n");
                } else {
                    sb.append("✗ ").append(base).append(" → HTTP ").append(code).append("\n");
                }
            } catch (Exception e) {
                sb.append("✗ ").append(base).append(" → ").append(e.getClass().getSimpleName()).append("\n");
            } finally {
                if (conn != null) conn.disconnect();
            }
        }
        return sb.toString().trim();
    }

    private static String readStream(InputStream is) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        byte[] buf = new byte[4096];
        int n;
        while ((n = is.read(buf)) > 0) {
            bos.write(buf, 0, n);
        }
        return new String(bos.toByteArray(), StandardCharsets.UTF_8);
    }
}
