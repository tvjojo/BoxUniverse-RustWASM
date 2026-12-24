//! 刚体

use glam::Vec3;

/// 刚体类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyType {
    /// 静态刚体（不受力影响）
    Static,
    /// 动态刚体（受力和碰撞影响）
    Dynamic,
    /// 运动学刚体（不受力影响，但可以影响其他对象）
    Kinematic,
}

/// 刚体
pub struct RigidBody {
    body_type: BodyType,
    position: Vec3,
    velocity: Vec3,
    acceleration: Vec3,
    force: Vec3,
    mass: f32,
    inv_mass: f32,
    restitution: f32,
    friction: f32,
    use_gravity: bool,
    is_sleeping: bool,
    sleep_timer: f32,
    linear_damping: f32,
    angular_velocity: Vec3,
    angular_damping: f32,
}

impl RigidBody {
    /// 创建动态刚体
    pub fn dynamic() -> Self {
        Self {
            body_type: BodyType::Dynamic,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            acceleration: Vec3::ZERO,
            force: Vec3::ZERO,
            mass: 1.0,
            inv_mass: 1.0,
            restitution: 0.5,
            friction: 0.5,
            use_gravity: true,
            is_sleeping: false,
            sleep_timer: 0.0,
            linear_damping: 0.01,
            angular_velocity: Vec3::ZERO,
            angular_damping: 0.01,
        }
    }
    
    /// 创建静态刚体
    pub fn static_body() -> Self {
        Self {
            body_type: BodyType::Static,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            acceleration: Vec3::ZERO,
            force: Vec3::ZERO,
            mass: f32::INFINITY,
            inv_mass: 0.0,
            restitution: 0.5,
            friction: 0.5,
            use_gravity: false,
            is_sleeping: false,
            sleep_timer: 0.0,
            linear_damping: 0.0,
            angular_velocity: Vec3::ZERO,
            angular_damping: 0.0,
        }
    }
    
    /// 创建运动学刚体
    pub fn kinematic() -> Self {
        Self {
            body_type: BodyType::Kinematic,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            acceleration: Vec3::ZERO,
            force: Vec3::ZERO,
            mass: f32::INFINITY,
            inv_mass: 0.0,
            restitution: 0.5,
            friction: 0.5,
            use_gravity: false,
            is_sleeping: false,
            sleep_timer: 0.0,
            linear_damping: 0.0,
            angular_velocity: Vec3::ZERO,
            angular_damping: 0.0,
        }
    }
    
    /// 获取刚体类型
    pub fn body_type(&self) -> BodyType {
        self.body_type
    }
    
    /// 检查是否为静态刚体
    pub fn is_static(&self) -> bool {
        self.body_type == BodyType::Static
    }
    
    /// 检查是否为动态刚体
    pub fn is_dynamic(&self) -> bool {
        self.body_type == BodyType::Dynamic
    }
    
    /// 检查是否为运动学刚体
    pub fn is_kinematic(&self) -> bool {
        self.body_type == BodyType::Kinematic
    }
    
    /// 设置位置
    pub fn set_position(&mut self, position: Vec3) {
        self.position = position;
    }
    
    /// 获取位置
    pub fn position(&self) -> Vec3 {
        self.position
    }
    
    /// 设置速度
    pub fn set_velocity(&mut self, velocity: Vec3) {
        self.velocity = velocity;
    }
    
    /// 获取速度
    pub fn velocity(&self) -> Vec3 {
        self.velocity
    }
    
    /// 设置质量
    pub fn set_mass(&mut self, mass: f32) {
        self.mass = mass;
        self.inv_mass = if mass > 0.0 { 1.0 / mass } else { 0.0 };
    }
    
    /// 获取质量
    pub fn mass(&self) -> f32 {
        self.mass
    }
    
    /// 获取逆质量
    pub fn inv_mass(&self) -> f32 {
        self.inv_mass
    }
    
    /// 设置弹性系数
    pub fn set_restitution(&mut self, restitution: f32) {
        self.restitution = restitution.clamp(0.0, 1.0);
    }
    
    /// 获取弹性系数
    pub fn restitution(&self) -> f32 {
        self.restitution
    }
    
    /// 设置摩擦系数
    pub fn set_friction(&mut self, friction: f32) {
        self.friction = friction.clamp(0.0, 1.0);
    }
    
    /// 获取摩擦系数
    pub fn friction(&self) -> f32 {
        self.friction
    }
    
    /// 设置是否使用重力
    pub fn set_use_gravity(&mut self, use_gravity: bool) {
        self.use_gravity = use_gravity;
    }
    
    /// 检查是否使用重力
    pub fn has_gravity(&self) -> bool {
        self.use_gravity
    }
    
    /// 应用力（并唤醒睡眠体）
    pub fn apply_force(&mut self, force: Vec3) {
        self.force += force;
        self.wake_up();
    }
    
    /// 应用冲量（并唤醒睡眠体）
    pub fn apply_impulse(&mut self, impulse: Vec3) {
        if self.is_sleeping {
            self.wake_up();
        }
        self.velocity += impulse * self.inv_mass;
    }

    /// 取出并清空累积外力（求解器每个子步调用一次）。
    pub fn take_force(&mut self) -> Vec3 {
        std::mem::take(&mut self.force)
    }

    /// 线性阻尼（每个固定子步乘 `1 - damping`）。
    pub fn linear_damping(&self) -> f32 {
        self.linear_damping
    }

    /// 唤醒刚体并清除睡眠计时。
    pub fn wake_up(&mut self) {
        self.is_sleeping = false;
        self.sleep_timer = 0.0;
    }

    /// 睡眠计时（秒）。
    pub fn sleep_timer(&self) -> f32 {
        self.sleep_timer
    }

    pub fn add_sleep_time(&mut self, delta_time: f32) {
        self.sleep_timer += delta_time;
    }

    pub fn reset_sleep_timer(&mut self) {
        self.sleep_timer = 0.0;
    }
    
    /// 更新物理状态
    pub fn update(&mut self, delta_time: f32) {
        if self.is_static() || self.is_sleeping {
            return;
        }
        
        // 计算加速度
        self.acceleration = self.force * self.inv_mass;
        
        // 更新速度
        self.velocity += self.acceleration * delta_time;
        
        // 应用线性阻尼
        self.velocity *= 1.0 - self.linear_damping;
        
        // 更新位置
        self.position += self.velocity * delta_time;
        
        // 更新角速度
        self.angular_velocity *= 1.0 - self.angular_damping;
        
        // 清除力
        self.force = Vec3::ZERO;
    }
    
    /// 设置线性阻尼
    pub fn set_linear_damping(&mut self, damping: f32) {
        self.linear_damping = damping.clamp(0.0, 1.0);
    }
    
    /// 设置角速度
    pub fn set_angular_velocity(&mut self, angular_velocity: Vec3) {
        self.angular_velocity = angular_velocity;
    }
    
    /// 获取角速度
    pub fn angular_velocity(&self) -> Vec3 {
        self.angular_velocity
    }
    
    /// 设置睡眠状态
    pub fn set_sleeping(&mut self, sleeping: bool) {
        self.is_sleeping = sleeping;
    }
    
    /// 检查是否在睡眠
    pub fn is_sleeping(&self) -> bool {
        self.is_sleeping
    }
}
