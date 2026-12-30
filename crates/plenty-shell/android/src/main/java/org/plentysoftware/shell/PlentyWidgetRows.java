package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.appwidget.AppWidgetManager;
import android.content.Context;
import android.content.Intent;
import android.widget.RemoteViews;
import android.widget.RemoteViewsService;

import java.util.ArrayList;
import java.util.List;

/**
 * The rows of a widget's scrolling list (docs/SHELL.md "Widgets with a list"): Android asks this service for them, and
 * it hands over what the app's Rust last said (asking again if the app's process had gone). Each row is drawn from
 * the app's row layout; a tap on a row's tick comes back to Rust, a tap on its words opens the app, both through
 * PlentyWidgetTap. No logic here. Not final, so an app can keep an older name.
 */
public class PlentyWidgetRows extends RemoteViewsService {
    @Override
    public RemoteViewsFactory onGetViewFactory(Intent intent) {
        int id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
        return new Rows(getApplicationContext(), id);
    }

    static final class Rows implements RemoteViewsFactory {
        private final Context context;
        private final int id;
        private String layout;
        private final List<List<String[]>> rows = new ArrayList<>();

        Rows(Context context, int id) {
            this.context = context;
            this.id = id;
        }

        @Override
        public void onCreate() {}

        @Override
        public void onDataSetChanged() {
            List<String[]> all = PlentyWidget.ROWS.get(id);
            String lay = PlentyWidget.ROW_LAYOUT.get(id);
            if (all == null || lay == null) {
                // the process started afresh: ask Rust again (drawing the widget fills ROWS)
                PlentyWidget.show(context, AppWidgetManager.getInstance(context), id, null);
                all = PlentyWidget.ROWS.get(id);
                lay = PlentyWidget.ROW_LAYOUT.get(id);
            }
            rows.clear();
            layout = lay;
            if (all == null) return;
            List<String[]> one = null;
            for (String[] p : all) {
                if ("row".equals(p[0])) {
                    one = new ArrayList<>();
                    rows.add(one);
                } else if (one != null) {
                    one.add(p);
                }
            }
        }

        @Override
        public void onDestroy() {
            rows.clear();
        }

        @Override
        public int getCount() {
            return rows.size();
        }

        @Override
        // the name is one of the app's own resources, looked up at run time: the shell is a library and can't see the app's R
        @SuppressLint("DiscouragedApi")
        public RemoteViews getViewAt(int position) {
            String pkg = context.getPackageName();
            int res = layout == null ? 0 : context.getResources().getIdentifier(layout, "layout", pkg);
            if (res == 0 || position < 0 || position >= rows.size()) return null;
            RemoteViews v = new RemoteViews(pkg, res);
            AppWidgetManager m = AppWidgetManager.getInstance(context);
            for (String[] p : rows.get(position)) PlentyWidget.apply(context, v, p, id, m, true);
            return v;
        }

        @Override
        public RemoteViews getLoadingView() {
            return null;
        }

        @Override
        public int getViewTypeCount() {
            return 1;
        }

        @Override
        public long getItemId(int position) {
            return position;
        }

        @Override
        public boolean hasStableIds() {
            return false;
        }
    }
}
