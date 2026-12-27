use super::group_library::folder_label;
use super::*;
use crate::app::lan::Dialog;
use crate::collab::protocol::SyncPayload;
use crate::database::shared;
use crate::models::{now, GroupFolder};
use uuid::Uuid;

impl PaperApp {
    pub(super) fn group_dialogs(&mut self, ctx: &egui::Context, p: &ThemePalette, zh: bool) {
        let Some(mut dialog) = self.lan.dialog.take() else {
            return;
        };
        let title = match &dialog {
            Dialog::Create(_) => {
                if zh {
                    "创建群组"
                } else {
                    "Create group"
                }
            }
            Dialog::Join { .. } => {
                if zh {
                    "加入群组"
                } else {
                    "Join group"
                }
            }
            Dialog::Info(_) => {
                if zh {
                    "群组连接信息"
                } else {
                    "Connection"
                }
            }
            Dialog::Folder { id, .. } => {
                if id.is_some() {
                    "重命名文件夹"
                } else {
                    "新建文件夹"
                }
            }
            Dialog::Share { .. } => "分享到群组",
            Dialog::Purge(_) => "彻底删除群组论文",
        };
        let mut open = !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut done = false;
        egui::Window::new(title).open(&mut open).id(egui::Id::new("group_dialog"))
            .collapsible(false).default_width(420.).resizable(false).show(ctx,|ui|{
                ui.set_width(425.);
                ui.add_space(6.);
                match &mut dialog{
                    Dialog::Create(name)=>{
                        ui.label("群组名称");
                        ui.add(egui::TextEdit::singleline(name).hint_text("例如 视觉计算课题组").char_limit(80).desired_width(f32::INFINITY));
                        ui.add_space(10.);
                        ui.label("这台电脑将托管公共论文库。软件运行时，成员可通过局域网地址和 6 位 PIN 加入。");
                        ui.weak("仅在可信局域网使用。普通 HTTP / WebSocket 传输未加密。");
                        ui.add_space(12.);
                        if primary_button_state(ui,p,"创建并启动",!name.trim().is_empty(),None,None).clicked(){
                            self.create_group(name);done=true;
                        }
                    }
                    Dialog::Join{addr,pin,previous}=>{
                        ui.horizontal(|ui|{
                            section_header(ui,p,"局域网发现");
                            if self.lan.jobs.contains_key("scan"){ui.spinner();}
                            else if ui.small_button("重新发现").clicked(){self.lan.scan();}
                        });
                        if self.lan.discovered.is_empty(){
                            ui.weak("若校园网限制广播，可直接输入群主提供的 IP 和端口。");
                        }
                        egui::ScrollArea::vertical().max_height(124.).show(ui,|ui|{
                            for g in &self.lan.discovered {
                                if previous.as_ref().is_some_and(|id|id!=&g.group_id){continue;}
                                if ui.selectable_label(*addr==g.host_addr,format!("{}  ·  {}　{}",g.group_name,g.host_name,g.host_addr)).clicked(){
                                    *addr=g.host_addr.clone();
                                }
                            }
                        });
                        ui.add_space(10.);
                        section_header(ui,p,"手动直连");
                        ui.add(egui::TextEdit::singleline(addr).hint_text("192.168.1.42:19876").desired_width(f32::INFINITY));
                        ui.add(egui::TextEdit::singleline(pin).password(true).char_limit(6).hint_text("6 位 PIN").desired_width(f32::INFINITY));
                        ui.weak("仅加入可信群组。Windows 同机双开可使用 127.0.0.1 和群组端口。");
                        ui.add_space(10.);
                        let busy=self.lan.jobs.contains_key("join");
                        if primary_button_state(ui,p,if busy{"正在加入…"}else{"加入群组"},!busy && !addr.is_empty()&&pin.len()==6,None,None).clicked(){
                            if let Err(e)=self.join_group(addr,pin,previous.as_deref()){self.set_notice(NoticeKind::Error,e);}
                        }
                        if self.notice_kind==NoticeKind::Error {ui.colored_label(p.error,&self.notice);}
                    }
                    Dialog::Info(id)=>{
                        if let Some(g)=self.groups.iter().find(|g|&g.id==id).cloned(){
                            ui.label(egui::RichText::new(&g.name).color(p.ink).size(19.));
                            ui.label(if g.role=="host"{"我是群主"}else{"我是成员"});
                            ui.separator();
                            ui.horizontal(|ui|{
                                ui.label("IP:Port");
                                ui.monospace(&g.host_addr);
                                if ui.small_button("复制地址").clicked(){ctx.copy_text(g.host_addr.clone());}
                            });
                            if g.role=="host"{
                                ui.horizontal(|ui|{
                                    ui.label("邀请 PIN");
                                    ui.label(egui::RichText::new(&g.pin).size(23.).color(p.primary).monospace());
                                    if ui.small_button("复制 PIN").clicked(){ctx.copy_text(g.pin.clone());}
                                });
                                if let Ok(addr)=g.host_addr.parse::<std::net::SocketAddr>(){
                                    ui.weak(format!("本机双开可使用 127.0.0.1:{}",addr.port()));
                                }
                                ui.label("只把 PIN 发给可信成员。退出软件后本机停止托管，下次启动将恢复。");
                                if !self.lan.connections.contains_key(id) && secondary_button(ui,p,"重启托管").clicked(){
                                    self.start_group(g.clone(),false);
                                }
                            }else if secondary_button(ui,p,"更换地址并重新连接").clicked(){
                                self.lan.join_dialog(Some(&g));done=true;
                            }
                            ui.weak(format!("已同步至事件 #{}",g.last_seq));
                            if let Some(reason)=self.lan.status.get(id){ui.colored_label(p.warning,reason);}
                        }
                    }
                    Dialog::Folder{group,id,parent,name}=>{
                        ui.label(format!("上级目录　{}",folder_label(&self.lan.folders,parent.as_deref())));
                        ui.add(egui::TextEdit::singleline(name).hint_text("文件夹名称").char_limit(100).desired_width(f32::INFINITY));
                        if primary_button_state(ui,p,"保存",!name.trim().is_empty(),None,None).clicked(){
                            let folder=GroupFolder{id:id.clone().unwrap_or_else(||Uuid::new_v4().to_string()),
                                group_id:group.clone(),parent_id:parent.clone(),name:name.trim().to_owned(),sort_order:0,updated_at:now(),deleted_at:None};
                            self.submit_notice(group,SyncPayload::FolderUpsert{folder});done=true;
                        }
                    }
                    Dialog::Share{paper,group,folder}=>{
                        ui.label(egui::RichText::new(&paper.title).strong());
                        ui.weak("会共享 PDF 与文献元数据。私人笔记、标签和个人批注保留在本机。");
                        ui.add_space(8.);
                        let label=self.groups.iter().find(|g|&g.id==group).map_or("选择群组",|g|g.name.as_str());
                        egui::ComboBox::from_id_salt("share_target").selected_text(label).width(345.).show_ui(ui,|ui|{
                            for g in &self.groups {if ui.selectable_value(group,g.id.clone(),&g.name).changed(){*folder=None;}}
                        });
                        let folders=shared::folders(&self.db,group).unwrap_or_default();
                        egui::ComboBox::from_id_salt("share_folder").width(345.).selected_text(folder_label(&folders,folder.as_deref())).show_ui(ui,|ui|{
                            ui.selectable_value(folder,None,"根目录");
                            for f in &folders {ui.selectable_value(folder,Some(f.id.clone()),folder_label(&folders,Some(&f.id)));}
                        });
                        ui.add_space(8.);
                        if primary_button_state(ui,p,"共享论文",self.lan.online.contains(group),Some("请先连接该群组"),None).clicked(){
                            self.upload_pdf(group,folder.clone(),paper.pdf_path.clone().into(),Some((**paper).clone()));
                            done=true;
                        }
                    }
                    Dialog::Purge(paper)=>{
                        ui.label(&paper.title);
                        ui.label("将从共享库移除论文、聊天室和批注，删除群主的共享 PDF。历史同步日志、备份和成员的本地副本仍可能保留。");
                        if danger_button(ui,p,"确认彻底删除").clicked(){
                            self.submit_notice(&paper.group_id,SyncPayload::PaperPurge{paper_id:paper.id.clone()});
                            done=true;
                        }
                    }
                }
                ui.add_space(6.);
            });
        if open && !done {
            self.lan.dialog = Some(dialog);
        }
    }
}
