using Microsoft.EntityFrameworkCore;

namespace RefUrl.Api.Data;

/// <summary>
/// Maps onto the shared schema. The schema belongs to the Atlas migrations in
/// <c>database/</c>: this context describes it and never creates or alters it
/// in a real database, so there are no EF migrations here.
/// </summary>
public sealed class RefUrlDbContext(DbContextOptions<RefUrlDbContext> options) : DbContext(options)
{
    public DbSet<User> Users => Set<User>();
    public DbSet<Url> Urls => Set<Url>();
    public DbSet<AppConfig> Configs => Set<AppConfig>();

    protected override void OnModelCreating(ModelBuilder modelBuilder)
    {
        modelBuilder.Entity<User>(user =>
        {
            user.ToTable("users");
            user.HasKey(u => u.Id);
            user.Property(u => u.Id).HasColumnName("id");
            user.Property(u => u.Email).HasColumnName("email").HasMaxLength(255);
            user.Property(u => u.Password).HasColumnName("password").HasMaxLength(255);
            user.Property(u => u.Name).HasColumnName("name").HasMaxLength(255);
            user.Property(u => u.CreatedAt).HasColumnName("created_at")
                .HasDefaultValueSql("CURRENT_TIMESTAMP").ValueGeneratedOnAdd();
            user.Property(u => u.UpdatedAt).HasColumnName("updated_at")
                .HasDefaultValueSql("CURRENT_TIMESTAMP").ValueGeneratedOnAdd();
            user.HasIndex(u => u.Email).IsUnique().HasDatabaseName("idx_email");
        });

        modelBuilder.Entity<Url>(url =>
        {
            url.ToTable("urls");
            url.HasKey(u => u.Id);
            url.Property(u => u.Id).HasColumnName("id");
            url.Property(u => u.Owner).HasColumnName("owner");
            url.Property(u => u.OriginalUrl).HasColumnName("original_url");
            url.Property(u => u.ShortCode).HasColumnName("short_code").HasMaxLength(10);
            url.Property(u => u.Title).HasColumnName("title").HasMaxLength(255);
            url.Property(u => u.Clicks).HasColumnName("clicks").HasDefaultValue(0L);
            url.Property(u => u.CreatedAt).HasColumnName("created_at")
                .HasDefaultValueSql("CURRENT_TIMESTAMP").ValueGeneratedOnAdd();
            url.Property(u => u.ClicksAt).HasColumnName("clicks_at")
                .HasDefaultValueSql("CURRENT_TIMESTAMP").ValueGeneratedOnAdd();
            url.HasIndex(u => u.ShortCode).IsUnique().HasDatabaseName("idx_short_code");
            url.HasOne<User>().WithMany().HasForeignKey(u => u.Owner)
                .HasConstraintName("fk_user").OnDelete(DeleteBehavior.SetNull);
        });

        modelBuilder.Entity<AppConfig>(config =>
        {
            config.ToTable("configs");
            config.HasKey(c => c.Id);
            config.Property(c => c.Id).HasColumnName("id");
            config.Property(c => c.Name).HasColumnName("CONFIG_NAME").HasMaxLength(255);
            config.Property(c => c.Value).HasColumnName("CONFIG_VALUE").HasMaxLength(255);
        });
    }
}
