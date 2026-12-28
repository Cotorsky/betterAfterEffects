using System;
using System.IO;
using System.Text;
using System.Diagnostics;
using System.Windows.Forms;
using System.Reflection;
[assembly: AssemblyTitle("BAE Panels")]
[assembly: AssemblyDescription("Local BAE profile launcher for Cotorsky workspaces")]
[assembly: AssemblyVersion("1.2.0.0")]
static class BaePanels {
    // Pass file names individually with Windows argv quoting. No shell.
    static string Arg(string s) {
        var r = new StringBuilder("\"");
        int n = 0;
        foreach(char c in s) {
            if(c == '\\') { n++; continue; }
            if(c == '"') r.Append('\\',2*n+1);
            else r.Append('\\',n);
            r.Append(c);
            n=0;
        }
        return r.Append('\\',2*n).Append('"').ToString();
    }
    [STAThread] static int Main(string[] args) {
        try {
            // Keep project names out of cmd.exe syntax, even when names
            // contain percent signs, parentheses, exclamation marks or &.
            string payload=Environment.GetEnvironmentVariable("BAE_EXPLORER_FILES_B64");
            if(args.Length==0 && !String.IsNullOrEmpty(payload)) {
                args=Encoding.UTF8.GetString(Convert.FromBase64String(payload)).Split('\0');
                foreach (string arg in args) {
                    if(arg=="--version")continue;
                    if(!Path.IsPathRooted(arg) || (!File.Exists(arg) && !Directory.Exists(arg)))
                        throw new ArgumentException("Please select an existing project.");
                }
            }
            var folder=AppDomain.CurrentDomain.BaseDirectory;
            var app=Path.Combine(folder,"bae.exe");
            var root=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"BAE");
            if(!File.Exists(app))throw new FileNotFoundException(app);
            // Preserve an explicitly supplied portable profile for isolated
            // launches. Never run the repair helper from a caller-supplied path.
            var supplied=Environment.GetEnvironmentVariable("BAE_HOME");
            bool portable=!String.IsNullOrWhiteSpace(supplied) &&
                Path.IsPathRooted(supplied) && File.Exists(Path.Combine(supplied,"config","preferences.json")) &&
                !String.Equals(Path.GetFullPath(supplied).TrimEnd(Path.DirectorySeparatorChar),
                    root,StringComparison.OrdinalIgnoreCase);
            var task=Path.Combine(root,"PanelRepair","20261228-0027");
            string script=Path.Combine(task,"apply_once.py");
            if(!portable && !File.Exists(Path.Combine(task,"panels-applied.json")) &&
               !File.Exists(Path.Combine(root,"State","bae-gui.pid")) && File.Exists(script)) {
                var setup=new ProcessStartInfo(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),@"Programs\Python\Python313\pythonw.exe"),"-I "+Arg(script));
                setup.WorkingDirectory=task;
                setup.UseShellExecute=false;
                setup.CreateNoWindow=true;
                using(var proc=Process.Start(setup)){
                    proc.WaitForExit();
                    if(proc.ExitCode!=0)MessageBox.Show("现有工作区与备份不同，请查看 BAE 的 PanelRepair 目录中的 launch-warning.txt。","BAE Panels");
                }
            }
            var p=new ProcessStartInfo(app,string.Join(" ",Array.ConvertAll(args,Arg)));
            p.UseShellExecute=false;
            p.WorkingDirectory=folder;
            p.EnvironmentVariables.Remove("BAE_EXPLORER_FILES_B64");
            p.EnvironmentVariables.Remove("BAE_GPU_CMD");
            p.EnvironmentVariables.Remove("LAUNCHER");
            if(!portable && Directory.Exists(Path.Combine(root,"data","CEP","extensions")) &&
               Directory.Exists(Path.Combine(root,"data","Scripts")) &&
               Directory.Exists(Path.Combine(root,"config")) &&
               Directory.Exists(Path.Combine(root,"plugins"))) p.EnvironmentVariables["BAE_HOME"]=root;
            using (var child=Process.Start(p)) {return child==null?1:0;}
        }catch(Exception e) { MessageBox.Show(e.Message,"BAE Panels");return 1; }
    }
}
