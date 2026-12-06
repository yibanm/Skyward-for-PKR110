package com.richkobe.skywardpreview;

import android.content.*;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.*;

/** Grants read access only to explicitly prepared preview backup archives. */
public final class BackupShareProvider extends ContentProvider {
    @Override public boolean onCreate() { return true; }
    private File resolve(Uri uri) throws IOException {
        if(uri.getPathSegments().size()!=1) throw new FileNotFoundException();
        File root=new File(getContext().getCacheDir(),"shared-backups").getCanonicalFile();
        File file=new File(root,uri.getLastPathSegment()).getCanonicalFile();
        if(!root.equals(file.getParentFile()) || !file.isFile() || !file.getName().endsWith(".zip")) throw new FileNotFoundException();
        return file;
    }
    @Override public ParcelFileDescriptor openFile(Uri uri,String mode) throws FileNotFoundException {
        if(!"r".equals(mode)) throw new FileNotFoundException("Read-only archive");
        try {return ParcelFileDescriptor.open(resolve(uri),ParcelFileDescriptor.MODE_READ_ONLY);}
        catch(IOException error) {throw new FileNotFoundException();}
    }
    @Override public String getType(Uri uri) {return "application/zip";}
    @Override public Cursor query(Uri uri,String[] projection,String selection,String[] arguments,String sortOrder) {
        try {
            File file=resolve(uri);
            String[] columns=projection==null?new String[]{OpenableColumns.DISPLAY_NAME,OpenableColumns.SIZE}:projection;
            MatrixCursor result=new MatrixCursor(columns);
            Object[] values=new Object[columns.length];
            for(int i=0;i<columns.length;i++) values[i]=OpenableColumns.DISPLAY_NAME.equals(columns[i])?file.getName():OpenableColumns.SIZE.equals(columns[i])?file.length():null;
            result.addRow(values);return result;
        } catch(IOException error) {return null;}
    }
    @Override public Uri insert(Uri uri,ContentValues values) {throw new UnsupportedOperationException();}
    @Override public int update(Uri uri,ContentValues values,String selection,String[] args) {throw new UnsupportedOperationException();}
    @Override public int delete(Uri uri,String selection,String[] args) {throw new UnsupportedOperationException();}
}
