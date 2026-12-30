import com.sivr.goya.ime.Virastar;

public class VirastarTest {
    static int fail = 0, n = 0;
    static void eq(String in, String want) {
        n++;
        String got = Virastar.clean(in);
        if (!want.equals(got)) { fail++; System.out.println("FAIL: [" + in + "] -> [" + got + "] want [" + want + "]"); }
        String again = Virastar.clean(got);
        if (!got.equals(again)) { fail++; System.out.println("NOT IDEMPOTENT: [" + got + "] -> [" + again + "]"); }
    }
    static void joint(String before, String next, String del, String txt) {
        n++;
        String[] r = Virastar.joint(before, next);
        String g = r == null ? "null" : r[0] + "|" + r[1];
        String w = del == null ? "null" : del + "|" + txt;
        if (!g.equals(w)) { fail++; System.out.println("FAIL joint: [" + before + "]+[" + next + "] -> " + g + " want " + w); }
    }
    public static void main(String[] a) {
        String Z = "\u200C";
        eq("hello, world? 3D mp3", "hello, world? 3D mp3");
        eq("فارسي را كمی درست تر می نويسيم", "فارسی را کمی درست" + Z + "تر می" + Z + "نویسیم");
        eq("من نمی دانم", "من نمی" + Z + "دانم");
        eq("کتاب ها و دفتر های من", "کتاب" + Z + "ها و دفتر" + Z + "های من");
        eq("بزرگ ترین شهر", "بزرگ" + Z + "ترین شهر");
        eq("سلام , خوبی ?", "سلام، خوبی؟");
        eq("سال 1403 فایل mp3", "سال ۱۴۰۳ فایل mp3");
        eq("خیلی   خوب", "خیلی خوب");
        eq("می" + Z + " روم", "می روم".replace(" ", Z));
        eq("کتاب‌ها", "کتاب‌ها");
        eq("ماهی می گیرد", "ماهی می" + Z + "گیرد");
        eq("همه می آیند.", "همه می" + Z + "آیند.");
        eq("سلام،خوبی", "سلام، خوبی");
        eq("تر و خشک", "تر و خشک");
        joint("من نمی", " دانم", "0", Z + "دانم");
        joint("من می ", "روم", "1", Z + "روم");
        joint("کتاب", " ها را", "0", Z + "ها را");
        joint("کتاب ", "ها را", "1", Z + "ها را");
        joint("سلام", " خوبی", null, null);
        joint("hello", " world", null, null);
        joint("ماهی", " ها", "0", Z + "ها");
        System.out.println((n - fail) + "/" + n + " passed");
        if (fail > 0) System.exit(1);
    }
}
