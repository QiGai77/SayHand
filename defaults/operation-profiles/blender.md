# Blender 常用建模技能

默认 Blender 左键选择键位。先确认焦点在正确编辑器、当前模式与选中对象；快捷键不符就用 F3 或可见菜单。连续数值按键分开执行，如 G、X、1、2、Enter，不是一个组合键。只用界面，不运行脚本；先验一处，再批量重复，变化不确定时看新画面。

数值变换使用独立快捷键，输入纯十进制数（例如 0.04、-0.032），再按 Enter。先检查首个轴的 N 面板尺寸；不匹配就检查鼠标所在编辑区、模式和单位，取消未确认操作并换可见数值框，不要重复盲输。按键发送成功不代表尺寸正确，也不能据此判断管理员权限。

## 通用操作
- F3：搜索操作（Operator Search）。
- F9：调整上一次操作参数。
- F2：重命名选中对象。
- Ctrl+Z：撤销。
- Ctrl+Shift+Z：重做。
- Ctrl+N：新建文件菜单。
- Ctrl+O：打开文件。
- Ctrl+S：保存。
- Ctrl+Shift+S：另存为。
- Ctrl+Space：最大化或还原当前编辑区。

## 正交视图（数字小键盘）
- numpad1：前视图。
- numpad3：右视图。
- numpad7：顶视图。
- Ctrl+numpad1：后视图。
- Ctrl+numpad3：左视图。
- Ctrl+numpad7：底视图。
- numpad5：切换透视/正交。
- numpad0：相机视图。
- numpad_decimal：聚焦选中物。
- Home：显示全部对象。

## 视口与显示
- MMB 拖动：旋转视图。
- Shift+MMB 拖动：平移视图。
- 滚轮：缩放视图。
- numpad_divide：局部视图/退出。
- numpad2/4/6/8：按步旋转视图。
- Z：着色方式菜单。
- Shift+Z：切换线框。
- Alt+Z：透视选择开关 X-Ray。
- N：属性侧栏（Item）。
- T：工具栏。

## 通用选择
- LMB：选中目标。
- Shift+LMB：增减选中项。
- A：全选当前模式对象/元素。
- Alt+A：取消全选。
- Ctrl+I：反选。
- B：框选。
- C：圆形选择，Esc 退出。
- W：切换选择工具（以当前键位为准）。
- H：隐藏选中项。
- Alt+H：显示被隐藏项。

## 物体模式
- Tab：物体/编辑模式切换。
- Shift+A：添加对象菜单。
- Shift+D：独立副本。
- Alt+D：关联副本，共享对象数据。
- Ctrl+J：合并对象，不能代替布尔并集。
- Ctrl+A：应用变换菜单。
- M：移动到集合。
- X：删除菜单，确认目标再删。
- Shift+H：隐藏未选中的对象。
- Ctrl+L：关联/传递数据菜单。

## 移动与旋转
- G：移动。
- R：旋转。
- S：缩放。
- G、X/Y/Z：沿指定轴移动。
- R、X/Y/Z：沿指定轴旋转。
- S、X/Y/Z：沿指定轴缩放。
- G、Shift+Z：限制在 XY 平面。
- S、Shift+Z：仅缩放 XY 平面。
- 重复同轴键：切换局部/全局轴，核对状态栏。
- Esc：取消正在进行的变换。

## 精确建模
- N > Item > Dimensions：输入并核对精确尺寸。
- N > Item > Location：输入精确位置。
- N > Item > Rotation：输入精确角度。
- N > Item > Scale：检查对象缩放。
- Ctrl+Tab：模式菜单，按可见选项选择。
- Shift+Tab：切换吸附。
- 变换中按 Ctrl：临时切换吸附。
- 变换中按 Shift：精细调整。
- 逗号 ,：变换坐标系菜单。
- 句号 .：轴心点菜单。

## 网格编辑选择
- 顶排 1：顶点选择。
- 顶排 2：边选择。
- 顶排 3：面选择。
- L：选择鼠标下相连网格。
- Shift+L：取消鼠标下相连选择。
- Ctrl+L：选择与已选元素相连的网格。
- Alt+LMB：选择边循环（合适工具与边模式）。
- Ctrl+Alt+LMB：选择边环。
- Ctrl+numpad_plus：扩展选择。
- Ctrl+numpad_minus：缩小选择。

## 常用网格修改
- E：挤出选中元素。
- Alt+E：挤出方式菜单。
- I：内插面（Inset）。
- Ctrl+R：添加环切并滑动。
- Ctrl+B：边倒角。
- Ctrl+Shift+B：顶点倒角。
- F：依据选中顶点创建边或面。
- K：切刀工具，完成后 Enter。
- M：合并选中顶点菜单。
- P：分离选中网格。

## 编辑网格补充
- G、G：沿相邻边滑移（合适网格选择）。
- Alt+S：沿法线收缩/膨胀。
- Ctrl+T：三角化。
- Alt+J：三角面转四边面。
- Y：拆分网格连接。
- V：撕裂顶点。
- Ctrl+E：边操作菜单。
- Ctrl+F：面操作菜单。
- Ctrl+V：顶点操作菜单（网格编辑模式）。
- Shift+G：选择类似元素菜单。

## 基本体（F3 或 Shift+A 可见菜单）
- Add Cube：立方体。
- Add Cylinder：圆柱。
- Add UV Sphere：UV 球。
- Add Icosphere：ICO 球。
- Add Plane：平面。
- Add Circle：圆环线。
- Add Cone：圆锥。
- Add Torus：圆环体。
- Add Grid：网格平面。
- Add Text：文本对象。

## 修改器（从可见 Add Modifier 菜单选择）
- Boolean Difference：用封闭切割体开孔。
- Boolean Union：将相交实体合为一个实体。
- Bevel：倒角修改器。
- Mirror：镜像修改器。
- Array：等距阵列修改器。
- Solidify：产生有厚度的表面。
- Subdivision Surface：细分曲面。
- Screw：旋转成型。
- Decimate：减少面数。
- Weld：合并近距离顶点，核对容差。

## 常用网格工具（F3 搜索名称）
- Bridge Edge Loops：桥接边循环。
- Grid Fill：网格填充。
- Subdivide：细分选中网格。
- Dissolve Edges：溶解选中边。
- Limited Dissolve：有限溶解。
- Fill Holes：填充孔洞。
- Shift+E：设置选中边的折痕权重（Edge Crease）。
- Spin：围绕指定轴旋转生成网格。
- Bisect：按平面切分（检查保留侧）。
- Merge by Distance：按明确距离合并顶点。

## 原点、游标与批量
- Shift+S：吸附菜单。
- Shift+C：重置游标并框显全场景，注意视图也会变化。
- Cursor to World Origin：吸附游标到世界原点。
- Cursor to Selected：游标到选择中心。
- Selection to Cursor：移动选择到游标。
- Origin to Geometry：原点到几何体。
- Origin to 3D Cursor：原点到 3D 游标。
- Ctrl+A > Scale：应用选中物体缩放。
- Shift+D、Esc、R、Z、角度、Enter：绕已确认轴心复制旋转。
- Shift+R：重复最后操作，先确认最后操作内容。

## 检查、整理与保存
- Shift+N：重算法线朝外。
- Ctrl+Shift+N：重算法线朝内（仅确有需求）。
- F3 Select Non-Manifold：边/顶点模式下取消选择后检查。
- F3 Delete Loose：检查并删除游离元素前确认范围。
- F3 Degenerate Dissolve：溶解退化网格，谨慎设容差。
- F3 Shade Flat：平面着色。
- F3 Shade Smooth by Angle：按角度平滑（版本菜单为准）。
- 视口 Overlays > Statistics：显示网格统计。
- Measure 工具：核对厚度、孔径、间距。
- 保存前查尺寸、连通性、布尔结果及残留切割体。
