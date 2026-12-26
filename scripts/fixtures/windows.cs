using System;
using System.Drawing;
using System.IO;
using System.Windows.Forms;
using System.Runtime.InteropServices;

class Fixture {
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    static string PathTo(string name) { return Path.Combine(AppDomain.CurrentDomain.BaseDirectory, name); }
    [STAThread] static void Main() {
        SetProcessDPIAware();
        File.AppendAllText(PathTo("starts"), "1");
        var first = new Form { Text="Detection fixture", StartPosition=FormStartPosition.Manual };
        var second = new Form { Text="" };
        var hidden = new Form();
        var decoy = hidden.Handle;
        first.Bounds = new Rectangle(80,90,360,240);
        first.Show();
        var original = first.Bounds;
        if(File.Exists(PathTo("edited"))) { original.X += 32; original.Width += 24; }
        bool moved = false;
        Action change = delegate {
            second.Hide();
            first.Bounds = new Rectangle(205,155,440,305);
            if(first.Bounds.X != original.X && first.Width != original.Width) {
                moved = true;
                File.WriteAllText(PathTo("moved"),"1");
            }
        };
        if(File.Exists(PathTo("move"))) change(); else second.Show();
        var timer = new Timer { Interval = 60 };
        timer.Tick += delegate {
            if(File.Exists(PathTo("quit"))) { Application.Exit(); return; }
            if(!moved && File.Exists(PathTo("move"))) change();
            if(moved && File.Exists(PathTo("check"))) {
                File.WriteAllText(PathTo("verified"), first.Bounds==original ? "yes" : "no");
                timer.Stop();
                Application.Exit();
            }
        };
        timer.Start();
        File.WriteAllText(PathTo("ready"),"1");
        Application.Run();
        GC.KeepAlive(hidden);
    }
}
