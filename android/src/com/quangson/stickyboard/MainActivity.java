package com.quangson.stickyboard;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.Editable;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * StickyBoard-Lite for Android (OnePlus 13R & Android 8+)
 * - Flexible grid: 1xN | 2x2 | 2x3
 * - Per-Note Sync control: Shared (⇄ Sync) vs Private to this phone (Riêng), plus Multi-Note Sync Selector
 * - Pin notes to top, Collapse to Title + 1-2 preview lines, 10 Colors + Custom RGB picker
 * - Bidirectional Per-Note LWW Sync over LAN (10.20.30.6:18420) -> Tailscale (100.72.95.4:18420)
 */
public class MainActivity extends Activity {

    private static final String PREFS = "stickyboard_prefs";
    private static final String KEY_GRID = "grid_mode"; // "1xN", "2x2", "2x3"
    private static final String KEY_URLS = "server_urls";
    private static final String KEY_TOKEN = "sync_token";
    private static final String KEY_DEVICE = "device_id";

    private static final String DEFAULT_URLS = "http://10.20.30.6:18420,http://100.72.95.4:18420";

    private static final int SCOPE_ALL = 0;
    private static final int SCOPE_SYNCED = 1;
    private static final int SCOPE_LOCAL = 2;

    private final List<NoteStore.Note> notes = new ArrayList<>();
    private final ExecutorService executor = Executors.newSingleThreadExecutor();
    private final Handler uiHandler = new Handler(Looper.getMainLooper());

    private File notesFile;
    private SharedPreferences prefs;
    private String gridMode = "2x2";
    private int filterScope = SCOPE_ALL;
    private String searchQuery = "";
    private String syncStatus = "Sync...";
    private boolean syncInFlight = false;
    private int nextColorIdx = 0;

    private LinearLayout gridContainer;
    private TextView syncBadgeView;
    private TextView btn1xN, btn2x2, btn2x3, btnScope, btnCollapseAll;

    private final Runnable periodicPoll = new Runnable() {
        @Override
        public void run() {
            triggerSync(false);
            uiHandler.postDelayed(this, 15000);
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
        notesFile = new File(getFilesDir(), "notes.json");

        handleProvisionIntent(getIntent());

        gridMode = prefs.getString(KEY_GRID, "2x2");
        if (!prefs.contains(KEY_URLS)) {
            prefs.edit().putString(KEY_URLS, DEFAULT_URLS).apply();
        }
        if (!prefs.contains(KEY_DEVICE)) {
            String model = Build.MODEL != null ? Build.MODEL.toLowerCase().replaceAll("[^a-z0-9]+", "-") : "android";
            prefs.edit().putString(KEY_DEVICE, model).apply();
        }

        notes.clear();
        notes.addAll(NoteStore.load(notesFile));

        setupWindowColors();
        setContentView(buildRootView());
        renderBoard();
        triggerSync(false);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        handleProvisionIntent(intent);
        triggerSync(false);
    }

    @Override
    protected void onResume() {
        super.onResume();
        uiHandler.removeCallbacks(periodicPoll);
        uiHandler.postDelayed(periodicPoll, 12000);
        triggerSync(false);
    }

    @Override
    protected void onPause() {
        super.onPause();
        uiHandler.removeCallbacks(periodicPoll);
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        uiHandler.removeCallbacks(periodicPoll);
        executor.shutdownNow();
    }

    private void handleProvisionIntent(Intent intent) {
        if (intent == null) return;
        String tok = intent.getStringExtra("sync_token");
        String urls = intent.getStringExtra("server_urls");
        String dev = intent.getStringExtra("device_id");
        SharedPreferences.Editor ed = prefs.edit();
        boolean touched = false;
        if (tok != null && !tok.isEmpty()) {
            ed.putString(KEY_TOKEN, tok);
            touched = true;
        }
        if (urls != null && !urls.isEmpty()) {
            ed.putString(KEY_URLS, urls);
            touched = true;
        }
        if (dev != null && !dev.isEmpty()) {
            ed.putString(KEY_DEVICE, dev);
            touched = true;
        }
        if (touched) ed.apply();
    }

    private void setupWindowColors() {
        Window w = getWindow();
        w.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS);
        w.setStatusBarColor(0xFF1E293B);
        w.setNavigationBarColor(0xFF0F172A);
    }

    private int dp(int v) {
        return Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, getResources().getDisplayMetrics()));
    }

    private GradientDrawable roundRect(int fillColor, int strokeColor, int strokePx, int radiusDp) {
        GradientDrawable gd = new GradientDrawable();
        gd.setColor(fillColor);
        gd.setCornerRadius(dp(radiusDp));
        if (strokePx > 0) {
            gd.setStroke(strokePx, strokeColor);
        }
        return gd;
    }

    private View buildRootView() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(0xFF0F172A);
        root.setFitsSystemWindows(true);

        // Top Bar Row 1: App Title + Sync Badge (opens Sync Selector/Action) + Settings + New Note
        LinearLayout topBar = new LinearLayout(this);
        topBar.setOrientation(LinearLayout.HORIZONTAL);
        topBar.setBackgroundColor(0xFF1E293B);
        topBar.setGravity(Gravity.CENTER_VERTICAL);
        topBar.setPadding(dp(12), dp(10), dp(10), dp(6));

        TextView title = new TextView(this);
        title.setText("StickyBoard");
        title.setTextColor(0xFFF8FAFC);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 17);
        title.setTypeface(null, Typeface.BOLD);
        topBar.addView(title, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        syncBadgeView = makePillButton(syncStatus, 0xFF334155, 0xFFF8FAFC, new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                showSyncOptionsDialog();
            }
        });
        topBar.addView(syncBadgeView, marginLp(dp(4), 0));

        TextView btnSettings = makePillButton("⚙", 0xFF334155, 0xFFF8FAFC, new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                showSettingsDialog();
            }
        });
        topBar.addView(btnSettings, marginLp(dp(4), 0));

        TextView btnNew = makePillButton("+ Mới", 0xFF0078D4, 0xFFFFFFFF, new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                createAndEditNewNote();
            }
        });
        topBar.addView(btnNew, marginLp(dp(4), 0));
        root.addView(topBar, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        // Top Bar Row 2: Grid modes (1xN | 2x2 | 2x3) + Scope (Tất cả / ⇄ Sync / Riêng) + Collapse All
        LinearLayout bar2 = new LinearLayout(this);
        bar2.setOrientation(LinearLayout.HORIZONTAL);
        bar2.setBackgroundColor(0xFF1E293B);
        bar2.setGravity(Gravity.CENTER_VERTICAL);
        bar2.setPadding(dp(10), dp(2), dp(10), dp(6));

        btn1xN = makePillButton("1xN", 0xFF334155, 0xFFF8FAFC, new View.OnClickListener() {
            @Override public void onClick(View v) { setGridMode("1xN"); }
        });
        btn2x2 = makePillButton("2x2", 0xFF334155, 0xFFF8FAFC, new View.OnClickListener() {
            @Override public void onClick(View v) { setGridMode("2x2"); }
        });
        btn2x3 = makePillButton("2x3", 0xFF334155, 0xFFF8FAFC, new View.OnClickListener() {
            @Override public void onClick(View v) { setGridMode("2x3"); }
        });
        btnScope = makePillButton("Tất cả", 0xFF334155, 0xFFF8FAFC, new View.OnClickListener() {
            @Override public void onClick(View v) {
                filterScope = (filterScope + 1) % 3;
                renderBoard();
            }
        });
        btnCollapseAll = makePillButton("Thu gọn", 0xFF334155, 0xFFF8FAFC, new View.OnClickListener() {
            @Override public void onClick(View v) { toggleCollapseAll(); }
        });

        bar2.addView(btn1xN, marginLp(0, dp(4)));
        bar2.addView(btn2x2, marginLp(0, dp(4)));
        bar2.addView(btn2x3, marginLp(0, dp(6)));
        bar2.addView(btnScope, marginLp(0, dp(4)));
        bar2.addView(btnCollapseAll, marginLp(0, 0));
        root.addView(bar2, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        // Top Bar Row 3: Clean Search bar
        LinearLayout bar3 = new LinearLayout(this);
        bar3.setOrientation(LinearLayout.HORIZONTAL);
        bar3.setBackgroundColor(0xFF1E293B);
        bar3.setPadding(dp(10), dp(0), dp(10), dp(8));

        EditText search = new EditText(this);
        search.setHint("Tìm ghi chú theo tiêu đề hoặc nội dung...");
        search.setHintTextColor(0xFF94A3B8);
        search.setTextColor(0xFFF8FAFC);
        search.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        search.setSingleLine(true);
        search.setBackground(roundRect(0xFF0F172A, 0xFF475569, dp(1), 8));
        search.setPadding(dp(10), dp(6), dp(10), dp(6));
        search.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) {
                searchQuery = s == null ? "" : s.toString();
                renderBoard();
            }
            @Override public void afterTextChanged(Editable s) {}
        });
        bar3.addView(search, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        root.addView(bar3, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        // Divider
        View div = new View(this);
        div.setBackgroundColor(0xFF334155);
        root.addView(div, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)));

        // Scrollable Board Canvas
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        gridContainer = new LinearLayout(this);
        gridContainer.setOrientation(LinearLayout.VERTICAL);
        gridContainer.setPadding(dp(8), dp(8), dp(8), dp(24));
        scroll.addView(gridContainer, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        root.addView(scroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        return root;
    }

    private LinearLayout.LayoutParams marginLp(int leftPx, int rightPx) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.leftMargin = leftPx;
        lp.rightMargin = rightPx;
        return lp;
    }

    private TextView makePillButton(String label, int bg, int fg, View.OnClickListener listener) {
        TextView tv = new TextView(this);
        tv.setText(label);
        tv.setTextColor(fg);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        tv.setTypeface(null, Typeface.BOLD);
        tv.setGravity(Gravity.CENTER);
        tv.setPadding(dp(10), dp(6), dp(10), dp(6));
        tv.setBackground(roundRect(bg, 0xFF475569, dp(1), 8));
        tv.setOnClickListener(listener);
        return tv;
    }

    private void setGridMode(String mode) {
        gridMode = mode;
        prefs.edit().putString(KEY_GRID, mode).apply();
        renderBoard();
    }

    private void updateModeButtons(boolean allCollapsed) {
        btn1xN.setBackground(roundRect("1xN".equals(gridMode) ? 0xFF0284C7 : 0xFF334155, 0xFF38BDF8, "1xN".equals(gridMode) ? dp(1) : 0, 8));
        btn2x2.setBackground(roundRect("2x2".equals(gridMode) ? 0xFF0284C7 : 0xFF334155, 0xFF38BDF8, "2x2".equals(gridMode) ? dp(1) : 0, 8));
        btn2x3.setBackground(roundRect("2x3".equals(gridMode) ? 0xFF0284C7 : 0xFF334155, 0xFF38BDF8, "2x3".equals(gridMode) ? dp(1) : 0, 8));

        String scopeLbl = filterScope == SCOPE_ALL ? "Tất cả" : (filterScope == SCOPE_SYNCED ? "⇄ Sync" : "Riêng");
        btnScope.setText(scopeLbl);
        btnScope.setBackground(roundRect(filterScope == SCOPE_ALL ? 0xFF334155 : 0xFF0284C7, 0xFF38BDF8, filterScope == SCOPE_ALL ? 0 : dp(1), 8));

        btnCollapseAll.setText(allCollapsed ? "Mở hết" : "Thu gọn");
        btnCollapseAll.setBackground(roundRect(allCollapsed ? 0xFF0284C7 : 0xFF334155, 0xFF475569, dp(1), 8));
        syncBadgeView.setText(syncStatus);
    }

    private void toggleCollapseAll() {
        boolean allCol = areAllActiveCollapsed();
        long now = System.currentTimeMillis();
        for (NoteStore.Note n : notes) {
            if (!n.deleted) {
                n.collapsed = !allCol;
                n.updatedAtMs = Math.max(now, n.updatedAtMs + 1);
            }
        }
        persistAndSync();
        renderBoard();
    }

    private boolean areAllActiveCollapsed() {
        boolean any = false;
        for (NoteStore.Note n : notes) {
            if (!n.deleted) {
                any = true;
                if (!n.collapsed) return false;
            }
        }
        return any;
    }

    private List<NoteStore.Note> filteredActiveNotes() {
        String q = searchQuery == null ? "" : searchQuery.trim().toLowerCase();
        List<NoteStore.Note> out = new ArrayList<>();
        for (NoteStore.Note n : notes) {
            if (n.deleted) continue;
            if (filterScope == SCOPE_SYNCED && !n.syncEnabled) continue;
            if (filterScope == SCOPE_LOCAL && n.syncEnabled) continue;
            if (q.isEmpty()
                || (n.title != null && n.title.toLowerCase().contains(q))
                || (n.body != null && n.body.toLowerCase().contains(q))) {
                out.add(n);
            }
        }
        return out;
    }

    private void renderBoard() {
        updateModeButtons(areAllActiveCollapsed());
        gridContainer.removeAllViews();

        List<NoteStore.Note> visible = filteredActiveNotes();
        if (visible.isEmpty()) {
            TextView empty = new TextView(this);
            String msg = filterScope == SCOPE_LOCAL
                ? "Chưa có note riêng trên máy này — bấm [+ Mới] để tạo note riêng"
                : "Chưa có ghi chú phù hợp — bấm [+ Mới] hoặc [Sync]";
            empty.setText(msg);
            empty.setTextColor(0xFF94A3B8);
            empty.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
            empty.setGravity(Gravity.CENTER);
            empty.setPadding(dp(16), dp(48), dp(16), dp(16));
            gridContainer.addView(empty);
            return;
        }

        int cols = "1xN".equals(gridMode) ? 1 : 2;
        boolean compact2x3 = "2x3".equals(gridMode);
        int expandedMinH = compact2x3 ? dp(148) : dp(205);
        int expandedMaxLines = compact2x3 ? 4 : 8;

        for (int i = 0; i < visible.size(); i += cols) {
            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            rowLp.bottomMargin = dp(8);

            for (int c = 0; c < cols; c++) {
                int idx = i + c;
                LinearLayout.LayoutParams cellLp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
                if (c > 0) cellLp.leftMargin = dp(8);
                if (idx < visible.size()) {
                    View card = buildNoteCard(visible.get(idx), expandedMinH, expandedMaxLines);
                    row.addView(card, cellLp);
                } else {
                    View spacer = new View(this);
                    row.addView(spacer, cellLp);
                }
            }
            gridContainer.addView(row, rowLp);
        }
    }

    private View buildNoteCard(final NoteStore.Note note, int expandedMinH, int expandedMaxLines) {
        int bg = NoteStore.argb(note.colorRgb);
        int hdrBg = NoteStore.headerColor(note.colorRgb);
        int txtCol = NoteStore.textColor(note.colorRgb);
        int mutedCol = NoteStore.mutedColor(note.colorRgb);
        int brdCol = NoteStore.borderColor(note.colorRgb, note.pinned);

        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(roundRect(bg, brdCol, dp(note.pinned ? 2 : 1), 10));
        card.setClipToOutline(true);
        if (!note.collapsed) {
            card.setMinimumHeight(expandedMinH);
        }

        // Row 1: Full-width readable Title + Collapse button (– / +) right on top-right
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setBackgroundColor(hdrBg);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setPadding(dp(8), dp(6), dp(4), dp(6));

        TextView tvTitle = new TextView(this);
        String prefix = note.pinned ? "★ " : "";
        tvTitle.setText(prefix + (TextUtils.isEmpty(note.title) ? "(Không tiêu đề)" : note.title));
        tvTitle.setTextColor(txtCol);
        tvTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        tvTitle.setTypeface(null, Typeface.BOLD);
        tvTitle.setSingleLine(true);
        tvTitle.setEllipsize(TextUtils.TruncateAt.END);
        tvTitle.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { showEditNoteDialog(note); }
        });
        header.addView(tvTitle, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        TextView bCol = makeCardMiniBtn(note.collapsed ? "+" : "–", Color.TRANSPARENT, txtCol);
        bCol.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                note.collapsed = !note.collapsed;
                note.updatedAtMs = Math.max(System.currentTimeMillis(), note.updatedAtMs + 1);
                persistAndSync();
                renderBoard();
            }
        });
        header.addView(bCol);
        card.addView(header, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        // Row 2: Body area
        // - Collapsed: clean 1-2 line preview with ellipsis
        // - Expanded: full preview lines (tap to open full editor)
        TextView tvBody = new TextView(this);
        String cleanBody = note.body == null ? "" : note.body.replace("\r\n", "\n");
        tvBody.setText(cleanBody.isEmpty() ? "(Chạm để ghi chú...)" : cleanBody);
        tvBody.setTextColor(cleanBody.isEmpty() ? mutedCol : txtCol);
        tvBody.setTextSize(TypedValue.COMPLEX_UNIT_SP, note.collapsed ? 12 : 13);
        tvBody.setPadding(dp(8), dp(6), dp(8), dp(6));
        tvBody.setEllipsize(TextUtils.TruncateAt.END);
        tvBody.setMaxLines(note.collapsed ? 2 : expandedMaxLines);
        tvBody.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { showEditNoteDialog(note); }
        });
        LinearLayout.LayoutParams bodyLp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f);
        card.addView(tvBody, note.collapsed ? new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT) : bodyLp);

        // Row 3: Compact action footer (Pin | ⇄ Sync / Riêng | Color | Delete)
        LinearLayout footer = new LinearLayout(this);
        footer.setOrientation(LinearLayout.HORIZONTAL);
        footer.setGravity(Gravity.CENTER_VERTICAL);
        footer.setPadding(dp(6), dp(2), dp(4), dp(5));

        TextView bSync = makeCardChip(
            note.syncEnabled ? "⇄ Sync" : "Riêng",
            note.syncEnabled ? 0xFF0284C7 : (NoteStore.isDark(note.colorRgb) ? 0xFF334155 : 0x22000000),
            note.syncEnabled ? 0xFFFFFFFF : mutedCol
        );
        bSync.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                note.syncEnabled = !note.syncEnabled;
                note.updatedAtMs = Math.max(System.currentTimeMillis(), note.updatedAtMs + 1);
                persistAndSync();
                renderBoard();
                Toast.makeText(
                    MainActivity.this,
                    note.syncEnabled ? "Đã bật đồng bộ cho note này" : "Đã chuyển sang Note riêng (chỉ trên máy này)",
                    Toast.LENGTH_SHORT
                ).show();
            }
        });
        footer.addView(bSync);

        View spacer = new View(this);
        footer.addView(spacer, new LinearLayout.LayoutParams(0, dp(1), 1f));

        TextView bPin = makeCardMiniBtn(note.pinned ? "★" : "P", note.pinned ? 0xFFD97706 : Color.TRANSPARENT, note.pinned ? 0xFFFFFFFF : mutedCol);
        bPin.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                note.pinned = !note.pinned;
                note.updatedAtMs = Math.max(System.currentTimeMillis(), note.updatedAtMs + 1);
                NoteStore.sortNotes(notes);
                persistAndSync();
                renderBoard();
            }
        });
        footer.addView(bPin);

        TextView bColor = makeCardMiniBtn("C", Color.TRANSPARENT, txtCol);
        bColor.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { showColorPickerDialog(note); }
        });
        footer.addView(bColor);

        TextView bDel = makeCardMiniBtn("×", Color.TRANSPARENT, mutedCol);
        bDel.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { confirmDeleteNote(note); }
        });
        footer.addView(bDel);

        card.addView(footer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        return card;
    }

    private TextView makeCardChip(String text, int bg, int fg) {
        TextView tv = new TextView(this);
        tv.setText(text);
        tv.setTextColor(fg);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        tv.setTypeface(null, Typeface.BOLD);
        tv.setPadding(dp(7), dp(3), dp(7), dp(3));
        tv.setBackground(roundRect(bg, 0, 0, 6));
        return tv;
    }

    private TextView makeCardMiniBtn(String text, int bg, int fg) {
        TextView tv = new TextView(this);
        tv.setText(text);
        tv.setTextColor(fg);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        tv.setTypeface(null, Typeface.BOLD);
        tv.setGravity(Gravity.CENTER);
        tv.setMinWidth(dp(26));
        tv.setMinHeight(dp(24));
        tv.setPadding(dp(4), dp(2), dp(4), dp(2));
        if (bg != Color.TRANSPARENT) {
            tv.setBackground(roundRect(bg, 0, 0, 6));
        }
        return tv;
    }

    private void createAndEditNewNote() {
        NoteStore.Note n = new NoteStore.Note();
        long now = System.currentTimeMillis();
        String dev = prefs.getString(KEY_DEVICE, "13r");
        boolean syncDefault = (filterScope != SCOPE_LOCAL);
        n.id = dev + "-" + now + "-" + (notes.size() + 1);
        n.title = syncDefault ? "Ghi chú mới" : "Note riêng 13R";
        n.body = "";
        n.colorRgb = NoteStore.PRESETS[nextColorIdx % 6].rgb;
        nextColorIdx++;
        n.pinned = false;
        n.collapsed = false;
        n.poppedOut = false;
        n.syncEnabled = syncDefault;
        n.updatedAtMs = now;
        n.deleted = false;
        notes.add(0, n);
        NoteStore.sortNotes(notes);
        persistAndSync();
        renderBoard();
        showEditNoteDialog(n);
    }

    private void showEditNoteDialog(final NoteStore.Note note) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(16), dp(12), dp(16), dp(8));

        final EditText etTitle = new EditText(this);
        etTitle.setHint("Tiêu đề ghi chú");
        etTitle.setText(note.title);
        etTitle.setTypeface(null, Typeface.BOLD);
        box.addView(etTitle);

        final EditText etBody = new EditText(this);
        etBody.setHint("Nội dung ghi chú...");
        etBody.setText(note.body == null ? "" : note.body.replace("\r\n", "\n"));
        etBody.setMinLines(6);
        etBody.setGravity(Gravity.TOP | Gravity.START);
        box.addView(etBody);

        final CheckBox cbSync = new CheckBox(this);
        cbSync.setText("⇄ Đồng bộ ghi chú này với PC / Laptop (bỏ chọn = Note riêng máy này)");
        cbSync.setChecked(note.syncEnabled);
        cbSync.setPadding(0, dp(8), 0, 0);
        box.addView(cbSync);

        new AlertDialog.Builder(this)
            .setTitle("Chỉnh sửa ghi chú")
            .setView(box)
            .setPositiveButton("Lưu", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    note.title = etTitle.getText().toString();
                    note.body = etBody.getText().toString().replace("\n", "\r\n");
                    note.syncEnabled = cbSync.isChecked();
                    note.updatedAtMs = Math.max(System.currentTimeMillis(), note.updatedAtMs + 1);
                    NoteStore.sortNotes(notes);
                    persistAndSync();
                    renderBoard();
                }
            })
            .setNeutralButton("Đổi màu", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    note.title = etTitle.getText().toString();
                    note.body = etBody.getText().toString().replace("\n", "\r\n");
                    note.syncEnabled = cbSync.isChecked();
                    note.updatedAtMs = Math.max(System.currentTimeMillis(), note.updatedAtMs + 1);
                    persistAndSync();
                    renderBoard();
                    showColorPickerDialog(note);
                }
            })
            .setNegativeButton("Đóng", null)
            .show();
    }

    private void showSyncOptionsDialog() {
        String[] opts = new String[]{
            "☑ Chọn từng Note để đồng bộ / để riêng...",
            "↻ Đồng bộ ngay (LAN / Tailscale)",
            "⚙ Cài đặt Server URL & Token"
        };
        new AlertDialog.Builder(this)
            .setTitle("Đồng bộ StickyBoard (" + syncStatus + ")")
            .setItems(opts, new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    if (which == 0) {
                        showMultiNoteSyncSelector();
                    } else if (which == 1) {
                        triggerSync(true);
                    } else {
                        showSettingsDialog();
                    }
                }
            })
            .show();
    }

    private void showMultiNoteSyncSelector() {
        final List<NoteStore.Note> active = new ArrayList<>();
        for (NoteStore.Note n : notes) {
            if (!n.deleted) active.add(n);
        }
        if (active.isEmpty()) {
            Toast.makeText(this, "Chưa có ghi chú nào", Toast.LENGTH_SHORT).show();
            return;
        }
        final String[] titles = new String[active.size()];
        final boolean[] checked = new boolean[active.size()];
        for (int i = 0; i < active.size(); i++) {
            NoteStore.Note n = active.get(i);
            String t = TextUtils.isEmpty(n.title) ? "(Không tiêu đề)" : n.title;
            titles[i] = t + (n.syncEnabled ? "  [⇄ Sync]" : "  [Riêng]");
            checked[i] = n.syncEnabled;
        }

        new AlertDialog.Builder(this)
            .setTitle("Chọn Notes để đồng bộ")
            .setMultiChoiceItems(titles, checked, new DialogInterface.OnMultiChoiceClickListener() {
                @Override public void onClick(DialogInterface dialog, int which, boolean isChecked) {
                    checked[which] = isChecked;
                }
            })
            .setPositiveButton("Lưu & Sync", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    long now = System.currentTimeMillis();
                    for (int i = 0; i < active.size(); i++) {
                        NoteStore.Note n = active.get(i);
                        if (n.syncEnabled != checked[i]) {
                            n.syncEnabled = checked[i];
                            n.updatedAtMs = Math.max(now, n.updatedAtMs + 1);
                        }
                    }
                    persistAndSync();
                    renderBoard();
                    triggerSync(true);
                }
            })
            .setNegativeButton("Hủy", null)
            .show();
    }

    private void showColorPickerDialog(final NoteStore.Note note) {
        String[] labels = new String[NoteStore.PRESETS.length + 1];
        for (int i = 0; i < NoteStore.PRESETS.length; i++) {
            NoteStore.ColorPreset p = NoteStore.PRESETS[i];
            labels[i] = (p.rgb == note.colorRgb ? "✓ " : "   ") + p.nameVi + " (" + p.nameEn + ")";
        }
        labels[NoteStore.PRESETS.length] = "🎨 Chọn màu tùy chỉnh (RGB)...";

        new AlertDialog.Builder(this)
            .setTitle("Chọn màu thẻ ghi chú")
            .setItems(labels, new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    if (which < NoteStore.PRESETS.length) {
                        note.colorRgb = NoteStore.PRESETS[which].rgb;
                        note.updatedAtMs = Math.max(System.currentTimeMillis(), note.updatedAtMs + 1);
                        persistAndSync();
                        renderBoard();
                    } else {
                        showCustomRgbDialog(note);
                    }
                }
            })
            .show();
    }

    private void showCustomRgbDialog(final NoteStore.Note note) {
        final int[] rgb = new int[]{
            (note.colorRgb >> 16) & 0xFF,
            (note.colorRgb >> 8) & 0xFF,
            note.colorRgb & 0xFF
        };

        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(18), dp(14), dp(18), dp(8));

        final TextView preview = new TextView(this);
        preview.setGravity(Gravity.CENTER);
        preview.setPadding(dp(12), dp(18), dp(12), dp(18));
        preview.setTypeface(null, Typeface.BOLD);
        box.addView(preview);

        final Runnable refreshPreview = new Runnable() {
            @Override public void run() {
                int c = (rgb[0] << 16) | (rgb[1] << 8) | rgb[2];
                preview.setBackground(roundRect(NoteStore.argb(c), NoteStore.borderColor(c, false), dp(1), 8));
                preview.setTextColor(NoteStore.textColor(c));
                preview.setText(String.format("Xem trước màu #%06X", c));
            }
        };
        refreshPreview.run();

        String[] names = new String[]{"Red (R)", "Green (G)", "Blue (B)"};
        for (int i = 0; i < 3; i++) {
            final int ch = i;
            TextView lbl = new TextView(this);
            lbl.setText(names[i]);
            lbl.setPadding(0, dp(8), 0, dp(2));
            box.addView(lbl);

            SeekBar sb = new SeekBar(this);
            sb.setMax(255);
            sb.setProgress(rgb[ch]);
            sb.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
                @Override public void onProgressChanged(SeekBar seekBar, int progress, boolean fromUser) {
                    rgb[ch] = progress;
                    refreshPreview.run();
                }
                @Override public void onStartTrackingTouch(SeekBar seekBar) {}
                @Override public void onStopTrackingTouch(SeekBar seekBar) {}
            });
            box.addView(sb);
        }

        new AlertDialog.Builder(this)
            .setTitle("Màu RGB tùy chỉnh")
            .setView(box)
            .setPositiveButton("Áp dụng", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    note.colorRgb = (rgb[0] << 16) | (rgb[1] << 8) | rgb[2];
                    note.updatedAtMs = Math.max(System.currentTimeMillis(), note.updatedAtMs + 1);
                    persistAndSync();
                    renderBoard();
                }
            })
            .setNegativeButton("Hủy", null)
            .show();
    }

    private void confirmDeleteNote(final NoteStore.Note note) {
        String msg = note.syncEnabled
            ? "Ghi chú \"" + (note.title == null ? "" : note.title) + "\" đang bật Sync nên sẽ xóa trên các máy đồng bộ."
            : "Xóa ghi chú riêng \"" + (note.title == null ? "" : note.title) + "\" trên máy này?";
        new AlertDialog.Builder(this)
            .setTitle("Xóa ghi chú?")
            .setMessage(msg)
            .setPositiveButton("Xóa", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    note.deleted = true;
                    note.updatedAtMs = Math.max(System.currentTimeMillis(), note.updatedAtMs + 1);
                    persistAndSync();
                    renderBoard();
                }
            })
            .setNegativeButton("Hủy", null)
            .show();
    }

    private void showSettingsDialog() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(16), dp(12), dp(16), dp(8));

        TextView lblUrls = new TextView(this);
        lblUrls.setText("Server URLs (LAN ưu tiên → Tailscale, cách nhau dấu phẩy):");
        box.addView(lblUrls);

        final EditText etUrls = new EditText(this);
        etUrls.setText(prefs.getString(KEY_URLS, DEFAULT_URLS));
        box.addView(etUrls);

        TextView lblTok = new TextView(this);
        lblTok.setText("Sync Token (khớp với PC-350DN):");
        lblTok.setPadding(0, dp(8), 0, 0);
        box.addView(lblTok);

        final EditText etTok = new EditText(this);
        etTok.setText(prefs.getString(KEY_TOKEN, ""));
        box.addView(etTok);

        new AlertDialog.Builder(this)
            .setTitle("Cài đặt Sync (LAN & Tailscale)")
            .setView(box)
            .setPositiveButton("Lưu & Sync", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    prefs.edit()
                        .putString(KEY_URLS, etUrls.getText().toString().trim())
                        .putString(KEY_TOKEN, etTok.getText().toString().trim())
                        .apply();
                    triggerSync(true);
                }
            })
            .setNeutralButton("Test kết nối", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface dialog, int which) {
                    final List<String> u = Arrays.asList(etUrls.getText().toString().split(","));
                    executor.execute(new Runnable() {
                        @Override public void run() {
                            final String report = SyncClient.checkHealth(u);
                            uiHandler.post(new Runnable() {
                                @Override public void run() {
                                    new AlertDialog.Builder(MainActivity.this)
                                        .setTitle("Kiểm tra kết nối PC-350DN")
                                        .setMessage(report.isEmpty() ? "Không có URL" : report)
                                        .setPositiveButton("OK", null)
                                        .show();
                                }
                            });
                        }
                    });
                }
            })
            .setNegativeButton("Đóng", null)
            .show();
    }

    private void persistAndSync() {
        NoteStore.save(notesFile, notes);
        triggerSync(false);
    }

    private void triggerSync(final boolean showToast) {
        if (syncInFlight) return;
        syncInFlight = true;
        final String rawUrls = prefs.getString(KEY_URLS, DEFAULT_URLS);
        final String token = prefs.getString(KEY_TOKEN, "");
        final String dev = prefs.getString(KEY_DEVICE, "13r");
        final List<String> urls = Arrays.asList(rawUrls.split(","));
        final List<NoteStore.Note> snapshot = new ArrayList<>(notes);

        executor.execute(new Runnable() {
            @Override public void run() {
                final SyncClient.SyncResult res = SyncClient.sync(urls, token, dev, snapshot);
                uiHandler.post(new Runnable() {
                    @Override public void run() {
                        syncInFlight = false;
                        if (res.ok && res.remoteNotes != null) {
                            boolean changed = NoteStore.mergeRemote(notes, res.remoteNotes);
                            if (changed) {
                                NoteStore.save(notesFile, notes);
                                renderBoard();
                            }
                            syncStatus = res.endpoint.contains("100.") ? "Tailscale ✓" : "LAN ✓";
                            updateModeButtons(areAllActiveCollapsed());
                            if (showToast) {
                                Toast.makeText(MainActivity.this, "Đã đồng bộ qua " + syncStatus, Toast.LENGTH_SHORT).show();
                            }
                        } else {
                            syncStatus = "Offline";
                            updateModeButtons(areAllActiveCollapsed());
                            if (showToast) {
                                Toast.makeText(MainActivity.this, "Sync lỗi: " + res.error, Toast.LENGTH_LONG).show();
                            }
                        }
                    }
                });
            }
        });
    }
}
