using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Reflection;
using System.Security.Cryptography;
using System.Windows.Forms;
using Microsoft.Win32;
[assembly:AssemblyVersion("0.7.13.0")]
[assembly:AssemblyProduct("Rusty Recorder")]
public interface IRegistration {
    Dictionary<string,object> Read();
    void Add(Dictionary<string,object> values);
    void Remove();
}
sealed class CurrentUser : IRegistration {
    const string Key = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\RustyRecorder";
    public Dictionary<string,object> Read() {
        using(var key = Registry.CurrentUser.OpenSubKey(Key)) {
            return key == null ? null : key.GetValueNames().ToDictionary(k => k,k => key.GetValue(k));
        }
    }
    public void Add(Dictionary<string,object> values) {
        if(Read()!=null) throw new IOException("An Installed apps entry already exists.");
        using(var key = Registry.CurrentUser.CreateSubKey(Key)){
            try { foreach(var pair in values) key.SetValue(pair.Key,pair.Value); }
            catch { Remove(); throw; }
        }
    }
    public void Remove(){ Registry.CurrentUser.DeleteSubKey(Key); }
}
public sealed class RecorderSetup {
    const string Name="Rusty Recorder", App="RustyRecorder.exe", Maintenance="Uninstall.exe";
    static readonly Assembly Binary=typeof(RecorderSetup).Assembly;
    static readonly string[] Files={App,"Source.zip","LICENSE.md","NOTICES.md"};
    readonly IRegistration registration;
    public readonly string Folder, Shortcut;
    string PathOf(string file){return Path.Combine(Folder,file);}
    public RecorderSetup(string programs,string menu,IRegistration store){
        registration=store;
        Folder=Path.Combine(programs,Name);
        Shortcut=Path.Combine(menu,Name+".lnk");
    }
    static string Hash(Stream stream){
        using(stream) using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(stream));
    }
    static string Digest(string path){return Hash(File.OpenRead(path));}
    static bool Regular(string path){
        return File.Exists(path) && (File.GetAttributes(path)&FileAttributes.ReparsePoint)==0;
    }
    static void Write(string path, Stream input){
        using(input) using(var target=new FileStream(path,FileMode.CreateNew,FileAccess.Write))input.CopyTo(target);
    }
    Dictionary<string,object> Values(string linkHash,string maintenanceHash){
        return new Dictionary<string,object>{
            {"DisplayName",Name},{"DisplayVersion",Binary.GetName().Version.ToString(3)},
            {"InstallLocation",Folder},{"DisplayIcon",PathOf(App)},
            {"UninstallString","\""+PathOf(Maintenance)+"\" --uninstall"},
            {"NoModify",1},{"NoRepair",1},{"ShortcutHash",linkHash},{"SetupHash",maintenanceHash}
        };
    }
    public void Install(){
        if(Directory.Exists(Folder)||File.Exists(Folder)||File.Exists(Shortcut)||Directory.Exists(Shortcut)||registration.Read()!=null)
            throw new IOException("An installation, folder or shortcut already exists. Nothing was replaced. Check Installed apps and keep any recordings safe.\n"+Folder);
        Directory.CreateDirectory(Folder);
        var created=new List<string>();
        try {
            foreach(string file in Files){
                Write(PathOf(file), Binary.GetManifestResourceStream(file));
                created.Add(PathOf(file));
            }
            Write(PathOf(Maintenance), File.OpenRead(Binary.Location));
            created.Add(PathOf(Maintenance));
            dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell",true));
            dynamic link=shell.CreateShortcut(Shortcut);
            link.TargetPath=PathOf(App);
            link.WorkingDirectory=Folder;
            link.IconLocation=PathOf(App)+",0";
            link.Save();
            created.Add(Shortcut);
            var values=Values(Digest(Shortcut),Digest(Binary.Location));
            values.Add("EstimatedSize",(int)((created.Sum(p=>new FileInfo(p).Length)+1023)/1024));
            registration.Add(values);
        } catch {
            foreach(string p in created) File.Delete(p);
            if(!Directory.EnumerateFileSystemEntries(Folder).Any())Directory.Delete(Folder);
            throw;
        }
    }
    public string Uninstall(string temp){
        var entry=registration.Read();
        string helper=PathOf(Maintenance);
        if(entry==null||!Regular(helper)||(File.GetAttributes(Folder)&FileAttributes.ReparsePoint)!=0)
            throw new IOException("Cannot verify this installation.");
        var expected=Values((string)entry["ShortcutHash"],Digest(Binary.Location));
        if(expected.Any(v=>!entry.ContainsKey(v.Key)||!object.Equals(entry[v.Key],v.Value))||
           entry.Count!=expected.Count+1||!entry.ContainsKey("EstimatedSize")||Digest(helper)!=(string)entry["SetupHash"])
            throw new IOException("Installation details changed. No files were removed.");
        foreach(string file in Files){
            string p=PathOf(file);
            if(Regular(p)&&Digest(p)==Hash(Binary.GetManifestResourceStream(file)))File.Delete(p);
        }
        if(Regular(Shortcut)&&Digest(Shortcut)==(string)entry["ShortcutHash"])File.Delete(Shortcut);
        string moved=Path.Combine(temp,"RustyRecorder-"+Guid.NewGuid().ToString("N")+".tmp");
        File.Move(helper,moved);
        try { registration.Remove(); }
        catch { File.Move(moved,helper); throw; }
        try {File.Delete(moved);} catch(IOException){} catch(UnauthorizedAccessException){}
        if(!Directory.EnumerateFileSystemEntries(Folder).Any())Directory.Delete(Folder);
        return File.Exists(moved)?moved:null;
    }
    [STAThread] static int Main(string[] args){
        try {
            bool remove=args.Length==1 && args[0]=="--uninstall";
            if(args.Length!=0&&!remove)return 2;
            var setup=new RecorderSetup(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs"),Environment.GetFolderPath(Environment.SpecialFolder.Programs),new CurrentUser());
            if(remove&&!string.Equals(Binary.Location,setup.PathOf(Maintenance),StringComparison.OrdinalIgnoreCase))throw new IOException("Use Windows Installed apps to remove Rusty Recorder.");
            string question=remove?"Remove Rusty Recorder, its Start shortcut and Installed apps entry for your account?\nRecordings, exports and preferences will be kept.":"Install Rusty Recorder for your account?\nAdds a Start menu shortcut and an Installed apps entry. Includes source and licenses.\n\n"+setup.Folder;
            if(MessageBox.Show(question,Name,MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)return 1;
            string note="Installed. Open Rusty Recorder from Start.";
            if(remove){
                string leftover=setup.Uninstall(Path.GetTempPath());
                note="Uninstalled. Recordings, preferences and changed files were kept.";
                if(leftover!=null)note+="\nAfter closing this window you can remove the temporary setup file.\n"+leftover;
            }else setup.Install();
            MessageBox.Show(note,Name);
            return 0;
        }catch(Exception e){MessageBox.Show("Setup could not finish. Close Rusty Recorder and retry.\n"+e.Message,Name,MessageBoxButtons.OK,MessageBoxIcon.Error);return 1;}
    }
}
