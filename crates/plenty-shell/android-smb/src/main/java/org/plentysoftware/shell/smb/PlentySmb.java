package org.plentysoftware.shell.smb;

import com.hierynomus.msdtyp.AccessMask;
import com.hierynomus.msfscc.FileAttributes;
import com.hierynomus.msfscc.fileinformation.FileAllInformation;
import com.hierynomus.msfscc.fileinformation.FileIdBothDirectoryInformation;
import com.hierynomus.mssmb2.SMB2CreateDisposition;
import com.hierynomus.mssmb2.SMB2ShareAccess;
import com.hierynomus.protocol.commons.EnumWithValue;
import com.hierynomus.smbj.SMBClient;
import com.hierynomus.smbj.SmbConfig;
import com.hierynomus.smbj.auth.AuthenticationContext;
import com.hierynomus.smbj.connection.Connection;
import com.hierynomus.smbj.session.Session;
import com.hierynomus.smbj.share.DiskEntry;
import com.hierynomus.smbj.share.DiskShare;
import com.hierynomus.smbj.share.File;
import com.hierynomus.smbj.share.Share;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.TimeUnit;

/**
 * An SMB share (Plenty Core 0.33.0: Plenty Files' and Plenty Music's network folders), through smbj, SMB 2 and 3
 * only. Rust (plenty_shell::smb) opens a share and gets a number for it, then lists, reads, writes and closes by that
 * number; every answer is JSON or bytes, and every problem a plain word Rust turns into the app's words ("logon",
 * "noshare", "denied", "unreachable", "notfound", "exists", "notdisk", "failed"). Paths are inside the share, with "/"
 * between folders. No logic here (docs/SHELL.md): when to encrypt is Rust's.
 */
public final class PlentySmb {
    private PlentySmb() {}

    private static final class Open {
        final SMBClient client;
        final Connection connection;
        final Session session;
        final DiskShare share;

        Open(SMBClient client, Connection connection, Session session, DiskShare share) {
            this.client = client;
            this.connection = connection;
            this.session = session;
            this.share = share;
        }
    }

    private static final Map<Integer, Open> OPEN = new HashMap<>();
    private static int next = 1;

    private static synchronized Open get(int handle) {
        return OPEN.get(handle);
    }

    /** The plain word for what went wrong (never the server's own text, which may carry names). */
    private static String problem(Throwable e) {
        String m = String.valueOf(e.getMessage()) + " " + e.getClass().getName();
        Throwable c = e.getCause();
        if (c != null) m += " " + c.getMessage() + " " + c.getClass().getName();
        if (m.contains("STATUS_LOGON_FAILURE") || m.contains("STATUS_ACCOUNT") || m.contains("STATUS_PASSWORD")) return "logon";
        if (m.contains("STATUS_BAD_NETWORK_NAME")) return "noshare";
        if (m.contains("STATUS_ACCESS_DENIED")) return "denied";
        if (m.contains("STATUS_OBJECT_NAME_NOT_FOUND") || m.contains("STATUS_OBJECT_PATH_NOT_FOUND")) return "notfound";
        if (m.contains("STATUS_OBJECT_NAME_COLLISION")) return "exists";
        if (m.contains("ConnectException") || m.contains("UnknownHost") || m.contains("SocketTimeout")
            || m.contains("NoRouteToHost") || m.contains("TransportException")) return "unreachable";
        return "failed";
    }

    private static String err(String word) {
        try {
            return new JSONObject().put("error", word).toString();
        } catch (Exception e) {
            return "{\"error\":\"failed\"}";
        }
    }

    private static String smbPath(String p) {
        String s = p == null ? "" : p;
        while (s.startsWith("/")) s = s.substring(1);
        while (s.endsWith("/")) s = s.substring(0, s.length() - 1);
        return s.replace('/', '\\');
    }

    /**
     * Opens a share: {"handle": n} or {"error": word}. A user written "DOMAIN\\name" logs on in that domain; no user
     * is a guest. "encrypt" asks for SMB 3's encryption and signing (Rust asks for it away from home).
     */
    public static String open(String host, int port, String user, String password, String shareName, boolean encrypt) {
        SMBClient client = new SMBClient(SmbConfig.builder()
            .withTimeout(30, TimeUnit.SECONDS)
            .withSoTimeout(60, TimeUnit.SECONDS)
            .withEncryptData(encrypt)
            .withSigningRequired(encrypt)
            .build());
        try {
            Connection connection = client.connect(host.trim(), port > 0 ? port : 445);
            String u = user == null ? "" : user;
            int slash = u.indexOf('\\');
            String domain = slash >= 0 ? u.substring(0, slash) : "";
            String name = slash >= 0 ? u.substring(slash + 1) : u;
            AuthenticationContext ctx = name.isEmpty() ? AuthenticationContext.anonymous()
                : new AuthenticationContext(name, (password == null ? "" : password).toCharArray(), domain);
            Session session = connection.authenticate(ctx);
            Share s = session.connectShare(smbPath(shareName));
            if (!(s instanceof DiskShare)) {
                quietly(s);
                quietly(client);
                return err("notdisk");
            }
            synchronized (PlentySmb.class) {
                int h = next++;
                OPEN.put(h, new Open(client, connection, session, (DiskShare) s));
                return new JSONObject().put("handle", h).toString();
            }
        } catch (Throwable e) {
            quietly(client);
            return err(problem(e));
        }
    }

    private static JSONObject item(String folder, String name, boolean dir, long size, long modified) throws Exception {
        String f = folder == null ? "" : folder.replaceAll("^/+|/+$", "");
        return new JSONObject().put("path", f.isEmpty() ? name : f + "/" + name).put("name", name).put("folder", dir)
            .put("size", size).put("modified", modified);
    }

    /** A folder's contents: a JSON array of {path, name, folder, size, modified}, or {"error": word}. */
    public static String list(int handle, String folder) {
        Open o = get(handle);
        if (o == null) return err("closed");
        try {
            JSONArray out = new JSONArray();
            for (FileIdBothDirectoryInformation i : o.share.list(smbPath(folder))) {
                String n = i.getFileName();
                if (".".equals(n) || "..".equals(n)) continue;
                boolean dir = EnumWithValue.EnumUtils.isSet(i.getFileAttributes(), FileAttributes.FILE_ATTRIBUTE_DIRECTORY);
                out.put(item(folder, n, dir, i.getEndOfFile(), i.getLastWriteTime().toEpochMillis()));
            }
            return out.toString();
        } catch (Throwable e) {
            return err(problem(e));
        }
    }

    /** One file or folder: {path, name, folder, size, modified}, or {"error": word}. */
    public static String stat(int handle, String path) {
        Open o = get(handle);
        if (o == null) return err("closed");
        try {
            FileAllInformation i = o.share.getFileInformation(smbPath(path));
            String p = path == null ? "" : path.replaceAll("^/+|/+$", "");
            int cut = p.lastIndexOf('/');
            return item(cut < 0 ? "" : p.substring(0, cut), cut < 0 ? p : p.substring(cut + 1),
                i.getStandardInformation().isDirectory(), i.getStandardInformation().getEndOfFile(),
                i.getBasicInformation().getLastWriteTime().toEpochMillis()).toString();
        } catch (Throwable e) {
            return err(problem(e));
        }
    }

    private static File openRead(DiskShare s, String path) {
        return s.openFile(smbPath(path), EnumSet.of(AccessMask.GENERIC_READ), null, SMB2ShareAccess.ALL,
            SMB2CreateDisposition.FILE_OPEN, null);
    }

    /** Up to "length" bytes from "offset" (Plenty Music plays as it reads); fewer at the end; null on a problem. */
    public static byte[] read(int handle, String path, long offset, int length) {
        Open o = get(handle);
        if (o == null || length < 0) return null;
        try (File f = openRead(o.share, path)) {
            byte[] buf = new byte[length];
            int got = 0;
            while (got < length) {
                int n = f.read(buf, offset + got, got, length - got);
                if (n <= 0) break;
                got += n;
            }
            if (got == length) return buf;
            byte[] out = new byte[got];
            System.arraycopy(buf, 0, out, 0, got);
            return out;
        } catch (Throwable e) {
            return null;
        }
    }

    /** Copies a file from the share to a file on the phone: "" when done, else the problem's word. */
    public static String download(int handle, String path, String local) {
        Open o = get(handle);
        if (o == null) return "closed";
        try (File f = openRead(o.share, path); InputStream in = f.getInputStream();
             OutputStream out = new FileOutputStream(local)) {
            byte[] buf = new byte[256 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            return "";
        } catch (Throwable e) {
            return problem(e);
        }
    }

    /** Copies a file on the phone to the share, over anything there: "" when done, else the problem's word. */
    public static String upload(int handle, String local, String path) {
        Open o = get(handle);
        if (o == null) return "closed";
        try (File f = o.share.openFile(smbPath(path), EnumSet.of(AccessMask.GENERIC_WRITE), null, SMB2ShareAccess.ALL,
                SMB2CreateDisposition.FILE_OVERWRITE_IF, null);
             OutputStream out = f.getOutputStream(); InputStream in = new FileInputStream(local)) {
            byte[] buf = new byte[256 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            return "";
        } catch (Throwable e) {
            return problem(e);
        }
    }

    /** Makes a folder: "" when done, else the problem's word. */
    public static String mkdir(int handle, String path) {
        Open o = get(handle);
        if (o == null) return "closed";
        try {
            o.share.mkdir(smbPath(path));
            return "";
        } catch (Throwable e) {
            return problem(e);
        }
    }

    /** Deletes a file, or a folder with everything in it: "" when done, else the problem's word. */
    public static String delete(int handle, String path, boolean folder) {
        Open o = get(handle);
        if (o == null) return "closed";
        try {
            if (folder) o.share.rmdir(smbPath(path), true);
            else o.share.rm(smbPath(path));
            return "";
        } catch (Throwable e) {
            return problem(e);
        }
    }

    /** Renames or moves inside the share: "" when done, else the problem's word. */
    public static String rename(int handle, String from, String to, boolean folder) {
        Open o = get(handle);
        if (o == null) return "closed";
        EnumSet<AccessMask> access = EnumSet.of(AccessMask.DELETE, AccessMask.GENERIC_READ);
        try (DiskEntry e = folder
                ? o.share.openDirectory(smbPath(from), access, null, SMB2ShareAccess.ALL, SMB2CreateDisposition.FILE_OPEN, null)
                : o.share.openFile(smbPath(from), access, null, SMB2ShareAccess.ALL, SMB2CreateDisposition.FILE_OPEN, null)) {
            e.rename(smbPath(to));
            return "";
        } catch (Throwable e) {
            return problem(e);
        }
    }

    /** Closes a share and its connection. */
    public static void close(int handle) {
        Open o;
        synchronized (PlentySmb.class) {
            o = OPEN.remove(handle);
        }
        if (o == null) return;
        quietly(o.share);
        quietly(o.session);
        quietly(o.connection);
        quietly(o.client);
    }

    private static void quietly(AutoCloseable c) {
        try {
            c.close();
        } catch (Throwable ignored) {
            // already gone
        }
    }
}
