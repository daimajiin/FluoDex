
from datetime import datetime
from decimal import Decimal

from sqlalchemy import (
    create_engine,
    String,
    Integer,
    Float,
    Text,
    DateTime,
    ForeignKey,
    Boolean,
    Numeric,
)
from sqlalchemy.orm import (
    DeclarativeBase,
    Mapped,
    mapped_column,
    relationship,
)


class Base(DeclarativeBase):
    pass


class Locality(Base):
    __tablename__ = "localities"

    id: Mapped[int] = mapped_column(
        Integer, primary_key=True
    )

    name: Mapped[str] = mapped_column(String(255))
    country: Mapped[str | None] = mapped_column(String(100))
    region: Mapped[str | None] = mapped_column(String(150))

    latitude: Mapped[float | None] = mapped_column(Float)
    longitude: Mapped[float | None] = mapped_column(Float)

    description: Mapped[str | None] = mapped_column(Text)

    # Knowledge level is separate from coordinate accuracy.
    location_level: Mapped[str] = mapped_column(
        String(30), default="unknown", nullable=False
    )
    coordinate_accuracy_m: Mapped[float | None] = mapped_column(Float)
    coordinate_source: Mapped[str | None] = mapped_column(String(255))

    specimens: Mapped[list["Specimen"]] = relationship(
        back_populates="locality"
    )


class Specimen(Base):
    __tablename__ = "specimens"

    id: Mapped[int] = mapped_column(
        Integer, primary_key=True
    )

    specimen_code: Mapped[str] = mapped_column(
        String(30), unique=True, index=True
    )

    mineral_name: Mapped[str] = mapped_column(
        String(255), index=True
    )

    variety: Mapped[str | None] = mapped_column(String(255))
    chemical_formula: Mapped[str | None] = mapped_column(
        String(255)
    )

    radioactivity_level: Mapped[int] = mapped_column(
        Integer, default=0, nullable=False, server_default="0"
    )
    toxicity_level: Mapped[int] = mapped_column(
        Integer, default=0, nullable=False, server_default="0"
    )
    hygroscopic: Mapped[bool] = mapped_column(
        Boolean, default=False, nullable=False, server_default="0"
    )

    locality_id: Mapped[int | None] = mapped_column(
        ForeignKey("localities.id")
    )

    acquisition_date: Mapped[datetime | None] = mapped_column(
        DateTime
    )

    acquisition_source: Mapped[str | None] = mapped_column(
        String(255)
    )

    purchase_price: Mapped[Decimal | None] = mapped_column(
        Numeric(14, 2)
    )
    purchase_currency: Mapped[str | None] = mapped_column(
        String(3)
    )

    weight_grams: Mapped[float | None] = mapped_column(Float)

    length_mm: Mapped[float | None] = mapped_column(Float)
    width_mm: Mapped[float | None] = mapped_column(Float)
    height_mm: Mapped[float | None] = mapped_column(Float)

    description: Mapped[str | None] = mapped_column(Text)

    created_at: Mapped[datetime] = mapped_column(
        DateTime, default=datetime.now
    )

    updated_at: Mapped[datetime] = mapped_column(
        DateTime,
        default=datetime.now,
        onupdate=datetime.now,
    )

    locality: Mapped[Locality | None] = relationship(
        back_populates="specimens"
    )

    fluorescence: Mapped[list["Fluorescence"]] = relationship(
        back_populates="specimen",
        cascade="all, delete-orphan",
    )

    photos: Mapped[list["Photo"]] = relationship(
        back_populates="specimen",
        cascade="all, delete-orphan",
    )

    secondary_minerals: Mapped[list["SecondaryMineral"]] = relationship(
        back_populates="specimen",
        cascade="all, delete-orphan",
        order_by="SecondaryMineral.id",
    )

    additional_names: Mapped[list["AdditionalName"]] = relationship(
        back_populates="specimen",
        cascade="all, delete-orphan",
        order_by="AdditionalName.id",
    )


class Fluorescence(Base):
    __tablename__ = "fluorescence"

    id: Mapped[int] = mapped_column(
        Integer, primary_key=True
    )

    specimen_id: Mapped[int] = mapped_column(
        ForeignKey("specimens.id", ondelete="CASCADE")
    )

    wavelength_nm: Mapped[float] = mapped_column(Float)

    uv_type: Mapped[str] = mapped_column(String(20))

    emission_color: Mapped[str | None] = mapped_column(
        String(100)
    )

    intensity: Mapped[str | None] = mapped_column(
        String(50)
    )

    phosphorescence: Mapped[bool] = mapped_column(
        Boolean, default=False
    )

    phosphorescence_duration: Mapped[str | None] = (
        mapped_column(String(100))
    )

    notes: Mapped[str | None] = mapped_column(Text)

    specimen: Mapped["Specimen"] = relationship(
        back_populates="fluorescence"
    )


class Photo(Base):
    __tablename__ = "photos"

    id: Mapped[int] = mapped_column(
        Integer, primary_key=True
    )

    specimen_id: Mapped[int] = mapped_column(
        ForeignKey("specimens.id", ondelete="CASCADE")
    )

    relative_path: Mapped[str] = mapped_column(Text)

    photo_type: Mapped[str] = mapped_column(
        String(30)
    )

    wavelength_nm: Mapped[float | None] = mapped_column(
        Float
    )

    description: Mapped[str | None] = mapped_column(Text)

    is_primary: Mapped[bool] = mapped_column(
        Boolean, default=False
    )

    created_at: Mapped[datetime] = mapped_column(
        DateTime, default=datetime.now
    )

    specimen: Mapped["Specimen"] = relationship(
        back_populates="photos"
    )



class SecondaryMineral(Base):
    """An additional mineral name associated with a specimen."""

    __tablename__ = "secondary_minerals"

    id: Mapped[int] = mapped_column(
        Integer, primary_key=True
    )

    specimen_id: Mapped[int] = mapped_column(
        ForeignKey("specimens.id", ondelete="CASCADE"),
        index=True,
    )

    name: Mapped[str] = mapped_column(String(255))

    specimen: Mapped["Specimen"] = relationship(
        back_populates="secondary_minerals"
    )


class AdditionalName(Base):
    """Alternative or translated names for the primary mineral."""

    __tablename__ = "additional_names"

    id: Mapped[int] = mapped_column(Integer, primary_key=True)

    specimen_id: Mapped[int] = mapped_column(
        ForeignKey("specimens.id", ondelete="CASCADE"),
        index=True,
    )

    name: Mapped[str] = mapped_column(String(255))

    specimen: Mapped["Specimen"] = relationship(
        back_populates="additional_names"
    )
