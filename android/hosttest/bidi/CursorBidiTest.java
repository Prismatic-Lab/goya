import com.sivr.goya.ime.CursorBidi;
public class CursorBidiTest {
  static int n=0,f=0;
  static void eq(String name, int got, int exp){ n++; if(got!=exp){f++; System.out.println("FAIL "+name+" got "+got+" exp "+exp);} }
  public static void main(String[] x){
    int B=-1,F=1;
    eq("fa right mid", CursorBidi.logicalDir("سل","ام",true,false),B);
    eq("fa left mid", CursorBidi.logicalDir("سل","ام",false,false),F);
    eq("fa right end", CursorBidi.logicalDir("سلام دنیا","",true,false),B);
    eq("fa left start", CursorBidi.logicalDir("","سلام",false,false),F);
    eq("fa right start", CursorBidi.logicalDir("","سلام",true,false),B);
    eq("fa across space", CursorBidi.logicalDir("سلام ","دنیا",true,false),B);
    eq("en right", CursorBidi.logicalDir("ab","cd",true,true),F);
    eq("en left", CursorBidi.logicalDir("ab","cd",false,true),B);
    eq("en end right", CursorBidi.logicalDir("hello","",true,false),F);
    eq("digits in fa para right", CursorBidi.logicalDir("قیمت ۱۲","۳ تومان",true,false),B);
    eq("empty fallback rtl right", CursorBidi.logicalDir("","",true,true),B);
    eq("empty fallback ltr right", CursorBidi.logicalDir("","",true,false),F);
    eq("newline stops", CursorBidi.before("abc\n"),0);
    eq("cluster fatha", CursorBidi.clusterBefore("سبَ"),2);
    eq("cluster emoji", CursorBidi.clusterAfter("👍🏽x"),4);
    eq("cluster zwnj", CursorBidi.clusterBefore("می\u200c"),2);
    eq("zwj family", CursorBidi.clusterBefore("a👨\u200d👩"),5); eq("cluster simple", CursorBidi.clusterAfter("ab"),1);
    System.out.println(n+" tests, "+f+" failed");
  }
}
