package com.richkobe.skywardpreview;

import android.app.Activity;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.InputStream;

public final class MainActivity extends Activity {
    private static final int INK = Color.rgb(28, 43, 67);
    private static final int MUTED = Color.rgb(92, 108, 133);
    private static final int BLUE = Color.rgb(74, 128, 247);
    private static final int PAGE = Color.rgb(243, 245, 249);
    private static final int WHITE = Color.WHITE;
    private static final Preview[] PAGES = {
        new Preview("主页", "Recovery 主界面与常用入口", "cover-home-light.png"),
        new Preview("解密", "锁屏密码解密与记住密码设置", "feature-decrypt-light.png"),
        new Preview("清除数据", "选择清理范围，并可单独保留内部存储", "feature-wipe-light.png"),
        new Preview("Root 模块", "查看、启用、禁用或移除已安装模块", "feature-modules-light.png"),
        new Preview("MCP", "新增客户端配置复制按钮", "feature-mcp-light.png"),
        new Preview("设置", "界面与导航设置", "feature-wlan-settings-light.png"),
        new Preview("Wi-Fi", "查看网络与保存连接设置", "feature-wlan-light.png")
    };

    private LinearLayout tabs;
    private ImageView screenshot;
    private TextView pageTitle;
    private TextView pageDescription;
    private TextView pageCount;
    private ScrollView screenshotScroll;
    private Bitmap currentBitmap;
    private int pageIndex;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Window window = getWindow();
        window.setStatusBarColor(PAGE);
        window.setNavigationBarColor(PAGE);
        window.getDecorView().setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(dp(16), dp(8), dp(16), dp(8));
        root.setBackgroundColor(PAGE);
        setContentView(root);

        root.addView(buildHeader(), new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, dp(58)));
        root.addView(buildPageHeading(), new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, dp(54)));
        root.addView(buildTabs(), new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, dp(48)));

        screenshotScroll = new ScrollView(this);
        screenshotScroll.setFillViewport(true);
        screenshotScroll.setClipToPadding(false);
        screenshotScroll.setBackground(rounded(WHITE, 22));
        screenshotScroll.setClipToOutline(true);
        screenshotScroll.setVerticalScrollBarEnabled(false);
        screenshot = new ImageView(this);
        screenshot.setAdjustViewBounds(true);
        screenshot.setScaleType(ImageView.ScaleType.FIT_CENTER);
        screenshot.setContentDescription("Recovery 静态界面截图");
        screenshotScroll.addView(screenshot, new ScrollView.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        LinearLayout.LayoutParams imageParams = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f);
        imageParams.topMargin = dp(3);
        imageParams.bottomMargin = dp(8);
        root.addView(screenshotScroll, imageParams);

        root.addView(buildFooter(), new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, dp(48)));
        renderPage(0);
    }

    private View buildHeader() {
        LinearLayout header = new LinearLayout(this);
        header.setGravity(Gravity.CENTER_VERTICAL);
        ImageView icon = new ImageView(this);
        icon.setImageResource(R.drawable.ic_skyward_lock);
        header.addView(icon, new LinearLayout.LayoutParams(dp(42), dp(42)));

        LinearLayout labels = new LinearLayout(this);
        labels.setOrientation(LinearLayout.VERTICAL);
        labels.setPadding(dp(11), 0, 0, 0);
        labels.addView(text("Skyward Recovery", 17, INK, true));
        labels.addView(text("OnePlus Ace 5 Pro · 静态界面预览", 12, MUTED, false));
        header.addView(labels, new LinearLayout.LayoutParams(0,
            ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        TextView badge = text("预览", 12, BLUE, true);
        badge.setPadding(dp(12), dp(7), dp(12), dp(7));
        badge.setBackground(rounded(Color.rgb(229, 237, 255), 30));
        header.addView(badge);
        return header;
    }

    private View buildPageHeading() {
        LinearLayout heading = new LinearLayout(this);
        heading.setOrientation(LinearLayout.VERTICAL);
        heading.setGravity(Gravity.CENTER_VERTICAL);
        pageTitle = text("界面预览", 19, INK, true);
        pageDescription = text("Recovery UI 静态预览", 12, MUTED, false);
        heading.addView(pageTitle);
        heading.addView(pageDescription);
        return heading;
    }

    private View buildTabs() {
        HorizontalScrollView scroller = new HorizontalScrollView(this);
        scroller.setHorizontalScrollBarEnabled(false);
        tabs = new LinearLayout(this);
        tabs.setGravity(Gravity.CENTER_VERTICAL);
        for (int i = 0; i < PAGES.length; i++) {
            final int target = i;
            TextView tab = text(PAGES[i].title, 12, MUTED, true);
            tab.setGravity(Gravity.CENTER);
            tab.setPadding(dp(14), dp(8), dp(14), dp(8));
            tab.setOnClickListener(view -> renderPage(target));
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, dp(36));
            params.rightMargin = dp(7);
            tabs.addView(tab, params);
        }
        scroller.addView(tabs, new HorizontalScrollView.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT));
        return scroller;
    }

    private View buildFooter() {
        LinearLayout footer = new LinearLayout(this);
        footer.setGravity(Gravity.CENTER_VERTICAL);
        TextView previous = button("‹  上一页", false);
        previous.setOnClickListener(view -> renderPage((pageIndex + PAGES.length - 1) % PAGES.length));
        footer.addView(previous, new LinearLayout.LayoutParams(0,
            ViewGroup.LayoutParams.MATCH_PARENT, 1f));

        pageCount = text("1 / " + PAGES.length, 12, MUTED, true);
        pageCount.setGravity(Gravity.CENTER);
        footer.addView(pageCount, new LinearLayout.LayoutParams(dp(72),
            ViewGroup.LayoutParams.MATCH_PARENT));

        TextView next = button("下一页  ›", true);
        next.setOnClickListener(view -> renderPage((pageIndex + 1) % PAGES.length));
        footer.addView(next, new LinearLayout.LayoutParams(0,
            ViewGroup.LayoutParams.MATCH_PARENT, 1f));
        return footer;
    }

    private void renderPage(int index) {
        pageIndex = index;
        Preview page = PAGES[index];
        pageTitle.setText(page.title);
        pageDescription.setText(page.description);
        pageCount.setText((index + 1) + " / " + PAGES.length);
        screenshot.setContentDescription(page.title + " Recovery 静态界面截图");
        screenshotScroll.smoothScrollTo(0, 0);

        for (int i = 0; i < tabs.getChildCount(); i++) {
            TextView tab = (TextView) tabs.getChildAt(i);
            boolean selected = i == index;
            tab.setTextColor(selected ? WHITE : MUTED);
            tab.setBackground(rounded(selected ? BLUE : WHITE, 30));
            tab.setSelected(selected);
        }

        try (InputStream input = getAssets().open("previews/" + page.asset)) {
            Bitmap next = BitmapFactory.decodeStream(input);
            if (next == null) throw new IllegalStateException("Invalid preview image");
            Bitmap old = currentBitmap;
            currentBitmap = next;
            screenshot.setImageBitmap(next);
            if (old != null && !old.isRecycled()) old.recycle();
        } catch (Exception error) {
            Toast.makeText(this, "无法读取界面预览：" + page.asset, Toast.LENGTH_LONG).show();
        }
    }

    private TextView button(String label, boolean primary) {
        TextView view = text(label, 13, primary ? WHITE : BLUE, true);
        view.setGravity(Gravity.CENTER);
        view.setBackground(rounded(primary ? BLUE : WHITE, 28));
        view.setClickable(true);
        view.setFocusable(true);
        return view;
    }

    private TextView text(String value, int sizeSp, int color, boolean bold) {
        TextView view = new TextView(this);
        view.setText(value);
        view.setTextSize(sizeSp);
        view.setTextColor(color);
        if (bold) view.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        view.setGravity(Gravity.CENTER_VERTICAL);
        return view;
    }

    private GradientDrawable rounded(int color, int radiusDp) {
        GradientDrawable drawable = new GradientDrawable();
        drawable.setColor(color);
        drawable.setCornerRadius(dp(radiusDp));
        return drawable;
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (currentBitmap != null && !currentBitmap.isRecycled()) {
            currentBitmap.recycle();
            currentBitmap = null;
        }
    }

    private static final class Preview {
        final String title;
        final String description;
        final String asset;

        Preview(String title, String description, String asset) {
            this.title = title;
            this.description = description;
            this.asset = asset;
        }
    }
}
