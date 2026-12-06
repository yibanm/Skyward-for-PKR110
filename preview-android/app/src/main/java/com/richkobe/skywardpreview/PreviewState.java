package com.richkobe.skywardpreview;

import org.json.JSONObject;

/** Small JSON helper shared by the Android host and MCP transport. */
final class PreviewState {
    private PreviewState() { }
    static JSONObject json(Object... pairs) {
        JSONObject result = new JSONObject();
        try { for (int i = 0; i < pairs.length; i += 2) result.put(pairs[i].toString(), pairs[i + 1]); }
        catch (Exception e) { throw new IllegalArgumentException(e); }
        return result;
    }
}
