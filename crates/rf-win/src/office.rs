//! Microsoft Office on this PC, driven through its own automation (COM late binding, the `IDispatch` way a VBScript would): Word,
//! Excel and PowerPoint save a file as PDF, Word opens a PDF and saves it as a Word document, Word puts several documents together.
//! Nothing is uploaded; Office does the work as if the user did it, hidden.
//!
//! SAFETY OF THE USER'S WORK: a [`Session`] remembers whether the Office program already had documents open when we came (the user
//! is working in it: PowerPoint is always one program for everyone, and Word and Excel may hand us the user's own). Then it closes
//! only what it opened and leaves the program running; otherwise it quits the program it started. Files are opened read-only, with
//! macros off (`AutomationSecurity` = force disable) and with no dialogs (a file that wants a password fails instead of asking).
//!
//! Blocks for seconds: a worker thread of its own only (the session makes it a single-threaded apartment).

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use windows::Win32::Foundation::DISP_E_PARAMNOTFOUND;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, CLSIDFromProgID, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, DISPATCH_FLAGS,
    DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO, IDispatch,
};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::{VARIANT, VT_ERROR};
use windows::core::{GUID, HSTRING, PCWSTR};

/// An Office program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Word,
    Excel,
    PowerPoint,
}

impl App {
    fn prog_id(self) -> &'static str {
        match self {
            App::Word => "Word.Application",
            App::Excel => "Excel.Application",
            App::PowerPoint => "PowerPoint.Application",
        }
    }

    /// The collection of open documents.
    fn documents(self) -> &'static str {
        match self {
            App::Word => "Documents",
            App::Excel => "Workbooks",
            App::PowerPoint => "Presentations",
        }
    }
}

/// Whether this Office program is installed (registered for automation). Quick: reads the registry.
pub fn installed(app: App) -> bool {
    unsafe { CLSIDFromProgID(&HSTRING::from(app.prog_id())).is_ok() }
}

/// An argument left out (Office takes its default).
fn missing() -> VARIANT {
    let mut v = VARIANT::default();
    unsafe {
        let inner = &mut v.Anonymous.Anonymous;
        inner.vt = VT_ERROR;
        inner.Anonymous.scode = DISP_E_PARAMNOTFOUND.0;
    }
    v
}

fn text(s: &str) -> VARIANT {
    VARIANT::from(s)
}

fn path_text(p: &Path) -> VARIANT {
    VARIANT::from(p.to_string_lossy().as_ref())
}

/// An automation object.
struct Disp(IDispatch);

impl Disp {
    fn id(&self, name: &str) -> Result<i32> {
        let wide = HSTRING::from(name);
        let names = [PCWSTR(wide.as_ptr())];
        let mut id = 0i32;
        unsafe { self.0.GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, 0x0400, &mut id) }.with_context(|| format!("Office has no {name}"))?;
        Ok(id)
    }

    fn invoke(&self, name: &str, flags: DISPATCH_FLAGS, args: Vec<VARIANT>) -> Result<VARIANT> {
        let id = self.id(name)?;
        // the arguments go last to first
        let mut args: Vec<VARIANT> = args.into_iter().rev().collect();
        let mut put = DISPID_PROPERTYPUT;
        let named = flags == DISPATCH_PROPERTYPUT;
        let params = DISPPARAMS {
            rgvarg: if args.is_empty() { std::ptr::null_mut() } else { args.as_mut_ptr() },
            rgdispidNamedArgs: if named { &mut put } else { std::ptr::null_mut() },
            cArgs: args.len() as u32,
            cNamedArgs: named as u32,
        };
        let mut result = VARIANT::default();
        let mut info = EXCEPINFO::default();
        let mut bad_arg = 0u32;
        let done = unsafe { self.0.Invoke(id, &GUID::zeroed(), 0x0400, flags, &params, Some(&mut result), Some(&mut info), Some(&mut bad_arg)) };
        let description = unsafe { std::mem::ManuallyDrop::take(&mut info.bstrDescription) }.to_string();
        unsafe {
            std::mem::ManuallyDrop::drop(&mut info.bstrSource);
            std::mem::ManuallyDrop::drop(&mut info.bstrHelpFile);
        }
        drop(args);
        match done {
            Ok(()) => Ok(result),
            Err(e) if !description.trim().is_empty() => Err(anyhow!("{}", description.trim())).context(format!("{name}: {e}")),
            Err(e) => Err(anyhow!("{name}: {e}")),
        }
    }

    fn get(&self, name: &str) -> Result<VARIANT> {
        self.invoke(name, DISPATCH_PROPERTYGET, Vec::new())
    }

    fn obj(&self, name: &str) -> Result<Disp> {
        let v = self.get(name)?;
        Ok(Disp(IDispatch::try_from(&v).with_context(|| format!("{name} is not an object"))?))
    }

    fn put(&self, name: &str, value: VARIANT) -> Result<()> {
        self.invoke(name, DISPATCH_PROPERTYPUT, vec![value]).map(drop)
    }

    fn call(&self, name: &str, args: Vec<VARIANT>) -> Result<VARIANT> {
        self.invoke(name, DISPATCH_METHOD | DISPATCH_PROPERTYGET, args)
    }

    fn call_obj(&self, name: &str, args: Vec<VARIANT>) -> Result<Disp> {
        let v = self.call(name, args)?;
        Ok(Disp(IDispatch::try_from(&v).with_context(|| format!("{name} gave no object"))?))
    }

    fn count(&self) -> i32 {
        self.get("Count").ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(0)
    }
}

/// An Office program at work for us; quits it (when we started it) when dropped.
pub struct Session {
    app: App,
    office: Disp,
    /// Whether the user had documents open in it when we came: then it is left running.
    users: bool,
}

impl Session {
    /// Starts (or joins) the program, hidden, with no dialogs and no macros.
    pub fn start(app: App) -> Result<Session> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        }
        let clsid = unsafe { CLSIDFromProgID(&HSTRING::from(app.prog_id())) }.with_context(|| format!("{} is not installed", app.prog_id()))?;
        let office: IDispatch = unsafe { CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER) }.with_context(|| format!("{} did not start", app.prog_id()))?;
        let office = Disp(office);
        let users = office.obj(app.documents()).map(|d| d.count() > 0).unwrap_or(false);
        // msoAutomationSecurityForceDisable: the files' macros do not run
        let _ = office.put("AutomationSecurity", VARIANT::from(3i32));
        match app {
            App::Word => {
                if !users {
                    let _ = office.put("Visible", VARIANT::from(false));
                }
                let _ = office.put("DisplayAlerts", VARIANT::from(0i32)); // wdAlertsNone
            }
            App::Excel => {
                if !users {
                    let _ = office.put("Visible", VARIANT::from(false));
                }
                let _ = office.put("DisplayAlerts", VARIANT::from(false));
                let _ = office.put("ScreenUpdating", VARIANT::from(false));
            }
            // PowerPoint cannot be hidden; it opens its presentations without a window instead
            App::PowerPoint => {
                let _ = office.put("DisplayAlerts", VARIANT::from(1i32)); // ppAlertsNone
            }
        }
        Ok(Session { app, office, users })
    }

    pub fn app(&self) -> App {
        self.app
    }

    fn open(&self, file: &Path) -> Result<Disp> {
        let docs = self.office.obj(self.app.documents())?;
        let doc = match self.app {
            // FileName, ConfirmConversions, ReadOnly, AddToRecentFiles, PasswordDocument, PasswordTemplate, Revert,
            // WritePasswordDocument, WritePasswordTemplate, Format, Encoding, Visible, OpenAndRepair, DocumentDirection, NoEncodingDialog
            App::Word => docs.call_obj(
                "Open",
                vec![
                    path_text(file),
                    VARIANT::from(false),
                    VARIANT::from(true),
                    VARIANT::from(false),
                    text(""),
                    text(""),
                    VARIANT::from(false),
                    text(""),
                    text(""),
                    missing(),
                    missing(),
                    VARIANT::from(false),
                    missing(),
                    missing(),
                    VARIANT::from(true),
                ],
            ),
            // FileName, UpdateLinks, ReadOnly, Format, Password, WriteResPassword, IgnoreReadOnlyRecommended, Origin, Delimiter,
            // Editable, Notify, Converter, AddToMru
            App::Excel => docs.call_obj(
                "Open",
                vec![
                    path_text(file),
                    VARIANT::from(0i32),
                    VARIANT::from(true),
                    missing(),
                    text(""),
                    text(""),
                    VARIANT::from(true),
                    missing(),
                    missing(),
                    VARIANT::from(false),
                    VARIANT::from(false),
                    missing(),
                    VARIANT::from(false),
                ],
            ),
            // FileName, ReadOnly (msoTrue), Untitled (msoFalse), WithWindow (msoFalse)
            App::PowerPoint => docs.call_obj("Open", vec![path_text(file), VARIANT::from(-1i32), VARIANT::from(0i32), VARIANT::from(0i32)]),
        };
        doc.with_context(|| format!("{} could not be opened", file.display()))
    }

    fn close(&self, doc: Disp) {
        let _ = match self.app {
            App::Word => doc.call("Close", vec![VARIANT::from(0i32)]), // wdDoNotSaveChanges
            App::Excel => doc.call("Close", vec![VARIANT::from(false)]),
            App::PowerPoint => doc.call("Close", Vec::new()),
        };
    }

    /// `file` as a PDF at `out` (a Word document, a workbook's every sheet, a presentation's every slide).
    pub fn to_pdf(&self, file: &Path, out: &Path) -> Result<()> {
        let doc = self.open(file)?;
        let done = match self.app {
            App::Word => doc.call("ExportAsFixedFormat", vec![path_text(out), VARIANT::from(17i32)]), // wdExportFormatPDF
            App::Excel => doc.call("ExportAsFixedFormat", vec![VARIANT::from(0i32), path_text(out)]), // xlTypePDF
            App::PowerPoint => doc.call("SaveAs", vec![path_text(out), VARIANT::from(32i32)]),     // ppSaveAsPDF
        };
        self.close(doc);
        done.map(drop).with_context(|| format!("{} could not be saved as PDF", file.display()))
    }

    /// A PDF opened by Word (it rebuilds the text, the tables and the pictures) and saved as a Word document at `out`.
    pub fn pdf_to_word(&self, pdf: &Path, out: &Path) -> Result<()> {
        if self.app != App::Word {
            bail!("only Word reads a PDF");
        }
        let doc = self.open(pdf)?;
        let done = doc.call("SaveAs2", vec![path_text(out), VARIANT::from(16i32)]); // wdFormatDocumentDefault
        self.close(doc);
        done.map(drop).with_context(|| format!("{} could not be saved as a Word document", pdf.display()))
    }

    /// The Word documents one after another in a new document at `out`, each from a new page when `page_breaks`. `each(i)` is told
    /// before file `i`; it returns false to stop.
    pub fn merge_word(&self, files: &[std::path::PathBuf], page_breaks: bool, out: &Path, each: &mut dyn FnMut(usize) -> bool) -> Result<()> {
        if self.app != App::Word {
            bail!("only Word puts Word documents together");
        }
        let doc = self.office.obj("Documents")?.call_obj("Add", Vec::new()).context("Word could not make a new document")?;
        let mut work = || -> Result<()> {
            for (i, f) in files.iter().enumerate() {
                if !each(i) {
                    bail!("stopped");
                }
                let end = doc.obj("Content")?;
                end.call("Collapse", vec![VARIANT::from(0i32)])?; // wdCollapseEnd
                if i > 0 && page_breaks {
                    end.call("InsertBreak", vec![VARIANT::from(7i32)])?; // wdPageBreak
                    end.call("Collapse", vec![VARIANT::from(0i32)])?;
                }
                end.call("InsertFile", vec![path_text(f)]).with_context(|| format!("{} could not be added", f.display()))?;
            }
            doc.call("SaveAs2", vec![path_text(out), VARIANT::from(16i32)]).context("the document could not be saved")?;
            Ok(())
        };
        let done = work();
        self.close(doc);
        done
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let left = self.office.obj(self.app.documents()).map(|d| d.count()).unwrap_or(0);
        if !self.users && left == 0 {
            let _ = self.office.call("Quit", Vec::new());
        } else if self.app == App::Excel {
            let _ = self.office.put("ScreenUpdating", VARIANT::from(true));
        }
    }
}
