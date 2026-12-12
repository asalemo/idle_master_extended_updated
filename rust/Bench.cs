using System;
using System.Reflection;
using HtmlAgilityPack;

class Bench {
    static void Main(string[] args) {
        var method = Assembly.LoadFrom(args[0]).GetType("IdleMasterExtended.Badge")
            .GetMethod("ReadRemainingCards", BindingFlags.NonPublic | BindingFlags.Static);
        var parse = (Func<HtmlNode,string>)Delegate.CreateDelegate(typeof(Func<HtmlNode,string>),method);
        const string fixture="<div class='badge_title_stats'><span class='progress_info_bold'>4 card drops remaining</span></div>";
        int total = 0;
        for(int i=-1;i<100000;i++) {
            var doc = new HtmlDocument();
            doc.LoadHtml(fixture);
            int n = int.Parse(parse(doc.DocumentNode));
            if(i==-1) { Console.WriteLine("READY"); Console.ReadLine(); }
            else total+=n;
        }
        Console.WriteLine(total);
    }
}
