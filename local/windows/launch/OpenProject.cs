using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Text;
using System.Windows.Forms;
[assembly: AssemblyTitle("BAE")]
[assembly: AssemblyProduct("BAE")]
[assembly: AssemblyDescription("BAE - Better After Effects")]
[assembly: AssemblyVersion("1.2.0.0")]
internal static class ProjectOpener {
    [STAThread] static int Main(string[] args) {
        try {
            var root=Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            var target=Path.Combine(root,@"BAE-dev\026\BAE-Parallel\启动 BAE GPU 缓冲模式.cmd");
            if(!File.Exists(target))throw new FileNotFoundException(target);
            foreach(string arg in args) {
                if(arg=="--version")continue;
                if(!Path.IsPathRooted(arg) || (!File.Exists(arg) && !Directory.Exists(arg)))throw new ArgumentException("Please select an existing project.");
            }
            // Execute exactly the same command as both shortcuts. The shell
            // sees only a fixed path, never the names supplied by Explorer.
            var p=new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,"cmd.exe"),
                "/d /v:off /s /c \"\"%BAE_GPU_CMD%\"\"");
            p.WorkingDirectory=Path.GetDirectoryName(target);
            p.UseShellExecute=false;
            p.CreateNoWindow=true;
            p.EnvironmentVariables["BAE_GPU_CMD"]=target;
            p.EnvironmentVariables.Remove("BAE_EXPLORER_FILES_B64");
            if(args.Length>0)
                p.EnvironmentVariables["BAE_EXPLORER_FILES_B64"] =
                    Convert.ToBase64String(Encoding.UTF8.GetBytes(String.Join("\0",args)));
            using(var child=Process.Start(p)){child.WaitForExit();return child.ExitCode;}
        }catch(Exception ex){MessageBox.Show(ex.Message,"BAE");return 1;}
    }
}
