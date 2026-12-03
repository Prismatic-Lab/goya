import com.sivr.goya.engine.Native;
import java.io.*; import java.nio.*; import java.nio.file.*;
public class JniTest {
  public static void main(String[] a) throws Exception {
    System.out.println("tinyasr version " + Native.version() + ", big cores " + Native.pinBigCores());
    long m = Native.load(a[0], a[1], 2);
    System.out.println("langs " + Native.langs(m));
    try { Native.load(a[2], a[1], 1); System.out.println("corrupt load: no error?!"); } catch (IOException e) { System.out.println("corrupt model rejected: " + e.getMessage()); }
    byte[] wav = Files.readAllBytes(Paths.get(a[2]));
    ShortBuffer sb = ByteBuffer.wrap(wav, 44, wav.length - 44).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer();
    short[] pcm = new short[sb.remaining()]; sb.get(pcm);
    long s = Native.sessionNew(m, a.length > 3 ? a[3] : "", 0, false);
    String last = "";
    for (int off = 0; off < pcm.length; off += 1600) {
      int n = Math.min(1600, pcm.length - off); short[] c = new short[n]; System.arraycopy(pcm, off, c, 0, n);
      String ev = Native.push(s, c, n); if (ev.contains("commit")) System.out.println("commit-event: " + ev.substring(0, Math.min(200, ev.length())));
      last = ev;
    }
    System.out.println("last partial: " + last.substring(0, Math.min(160, last.length())));
    System.out.println("finish: " + Native.finish(s));
    Native.sessionFree(s); Native.free(m);
  }
}
